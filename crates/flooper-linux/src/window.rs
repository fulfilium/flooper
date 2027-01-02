//! The window: keys and clicks become touches, and a frame of the panel is drawn on the pixels of the window, which
//! `softbuffer` shows.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, channel};
use std::thread;
use std::time::{Duration, Instant};

use clocked::Runner;
use components::{Can, Offers, Verb, offers};
use scene::{Point, Time};
use softbuffer::{Context, Surface};
use viewtree::Stroke::{self, Char, Enter, Escape, Left, Right};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::canvas::Screen;
use crate::clocks::Frame;
use crate::device::{self, Device, Stands};
use crate::keyboards::{Ends, Midi, listen};
use crate::light;
use crate::panel::{Given, Panel, Target, Touch};
use crate::paper::{Light, Paper, SIZE};
use crate::sides::Sides;
use crate::still::{Typesetter, beside};
use flooper::face::Spot;
use flooper::log::{Instrument, Run};

/// The frame the window draws at least this often.
const FRAME: Duration = Duration::from_millis(16);

/// What a key does.
#[derive(Clone, Copy)]
enum Command {
    Press(Target),
    Quit,
}

const DISC: Verb = Verb::new("The disc", &[Char(' '), Enter]);
const STOP: Verb = Verb::new("Stop", &[Char('s'), Char('S')]);
const LAYER: Verb = Verb::new("The last layer", &[Char('u'), Char('U')]);
const CORNER: Verb = Verb::new("The corner", &[Char('c'), Char('C')]);
const MICROPHONE: Verb = Verb::new("Microphone", &[Left]);
const STRINGS: Verb = Verb::new("Strings", &[Right]);
const QUIT: Verb = Verb::new("Quit", &[Escape]);

/// The keys of the window.
fn keys() -> Offers<Command, ()> {
    let press = |spot| Can::now(Command::Press(Target::Act(spot)));
    let choose = |plays| Can::now(Command::Press(Target::Choose(plays)));
    offers![
        DISC => press(Spot::Disc),
        STOP => press(Spot::Stop),
        LAYER => press(Spot::Layer),
        CORNER => press(Spot::Corner),
        MICROPHONE => choose(Instrument::Microphone),
        STRINGS => choose(Instrument::Strings),
        QUIT => Can::now(Command::Quit),
    ]
}

/// The key as a list names it. winit's names of keys are those of `KeyboardEvent.key`, which `Stroke::read` takes, but
/// for the space bar.
fn stroke(key: &Key) -> Option<Stroke> {
    match key.as_ref() {
        Key::Named(NamedKey::Space) => Some(Char(' ')),
        Key::Named(named) => Stroke::read(&format!("{named:?}"), false),
        // What is typed is a character and no name: a text that spells "Escape" is not that key. A space that is typed
        // is not the space bar either: winit names that one, and the keypad's types its space.
        Key::Character(typed) => {
            Stroke::read(typed, false).filter(|stroke| matches!(stroke, Char(c) if *c != ' '))
        }
        Key::Unidentified(_) | Key::Dead(_) => None,
    }
}

/// What the other threads tell the window.
#[derive(Clone, Copy)]
enum Told {
    Light(Light),
    Keyboards(Midi),
    Sound(Stands),
}

/// The window, its surface and what it keeps between events.
struct Open {
    window: Arc<Window>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    pointer: Point,
}

impl Open {
    fn paper(&self, light: Light) -> Paper {
        Paper {
            light,
            wide: self.window.inner_size().width,
        }
    }

    /// The point of the picture that is at a pixel of the window.
    #[allow(clippy::cast_possible_truncation)]
    fn point(&self, at: PhysicalPosition<f64>) -> Point {
        let per_point = f64::from(self.paper(Light::Day).per_point());
        Point {
            x: (at.x / per_point) as f32,
            y: (at.y / per_point) as f32,
        }
    }
}

struct App {
    panel: Panel,
    /// Wakes the typesetter.
    typeset: SyncSender<()>,
    light: Light,
    sound: Stands,
    keyboards: Midi,
    frames: Runner<Frame>,
    sides: Arc<Sides>,
    start: Instant,
    /// When the next frame is due.
    due: Instant,
    open: Option<Open>,
}

impl App {
    /// One tick of the frame clock, with a touch if one came, drawn onto the surface.
    fn frame(&mut self, touch: Option<Touch>) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let paper = open.paper(self.light);
        let given = Given {
            now: Time::from_nanos(
                u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX),
            ),
            touch,
            paper,
            sound: self.sound,
            keyboards: self.keyboards,
            missed: self.sides.deadlines.missed(),
        };
        self.frames.step(&mut self.panel, given);
        // It is awake already, or it ended, and then what was typeset stands.
        let _ = self.typeset.try_send(());

        let size = open.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return;
        };
        if open.surface.resize(width, height).is_err() {
            return;
        }
        let Ok(mut buffer) = open.surface.buffer_mut() else {
            return;
        };
        self.panel
            .paint(&mut Screen::new(&mut buffer, size.width as usize, paper));
        // The next frame draws anew.
        let _ = buffer.present();
    }

    fn pressed(&mut self, event: &ActiveEventLoop, key: &Key) {
        let keys = keys();
        match stroke(key).and_then(|stroke| keys.answer(stroke)) {
            Some((_, Can::Now(does))) => match does.call(()) {
                Command::Press(target) => self.frame(Some(Touch::Key(target))),
                Command::Quit => event.exit(),
            },
            // No key of the window is refused or waits for a second one.
            Some((_, Can::Not(_) | Can::Then(_))) | None => {}
        }
    }
}

impl ApplicationHandler<Told> for App {
    fn user_event(&mut self, _: &ActiveEventLoop, told: Told) {
        match told {
            Told::Light(light) => self.light = light,
            Told::Keyboards(keyboards) => self.keyboards = keyboards,
            Told::Sound(sound) => self.sound = sound,
        }
    }

    fn resumed(&mut self, event: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("flooper")
            .with_resizable(false)
            .with_inner_size(LogicalSize::new(SIZE.0, SIZE.1));
        let window = match event.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                eprintln!("no window: {error}");
                event.exit();
                return;
            }
        };
        let surface = Context::new(Arc::clone(&window))
            .and_then(|context| Surface::new(&context, Arc::clone(&window)));
        match surface {
            Ok(surface) => {
                self.open = Some(Open {
                    window,
                    surface,
                    pointer: Point { x: 0.0, y: 0.0 },
                });
            }
            Err(error) => {
                eprintln!("no surface to draw on: {error}");
                event.exit();
            }
        }
    }

    fn window_event(&mut self, event: &ActiveEventLoop, _: WindowId, what: WindowEvent) {
        match what {
            WindowEvent::CloseRequested => event.exit(),
            WindowEvent::RedrawRequested => self.frame(None),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        repeat: false,
                        ..
                    },
                // A key that was down already when the window came to the front is no press.
                is_synthetic: false,
                ..
            } => self.pressed(event, &logical_key),
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(open) = self.open.as_mut() {
                    open.pointer = open.point(position);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let pointer = self.open.as_ref().map(|open| open.pointer);
                self.frame(pointer.map(Touch::Pointer));
            }
            WindowEvent::Touch(finger) if finger.phase == TouchPhase::Started => {
                let pointer = self.open.as_ref().map(|open| open.point(finger.location));
                self.frame(pointer.map(Touch::Pointer));
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.due {
            self.due = now + FRAME;
            if let Some(open) = &self.open {
                open.window.request_redraw();
            }
        }
        event.set_control_flow(ControlFlow::WaitUntil(self.due));
    }
}

/// Opens the window and runs it until it is closed; `device` steps `sides` beside it and is closed with it, and what the
/// keyboards say goes into `hands`. Answers what was decided.
pub fn run(
    panel: Panel,
    typesetter: Typesetter,
    mut device: Device,
    hands: Ends,
    sides: Arc<Sides>,
) -> Result<Vec<Run>, winit::error::EventLoopError> {
    let events = EventLoop::with_user_event().build()?;
    let [desktop, keyboards, sound] = [(); 3].map(|()| events.create_proxy());
    // A window that is closed has no use for any of them.
    light::follow(move |light| {
        let _ = desktop.send_event(Told::Light(light));
    });
    listen(hands, move |midi| {
        let _ = keyboards.send_event(Told::Keyboards(midi));
    });
    let mut app = App {
        panel,
        typeset: beside(typesetter),
        light: Light::Day,
        sound: device.stands(),
        keyboards: Midi::of(&[]),
        frames: Runner::new(Frame),
        sides: Arc::clone(&sides),
        start: Instant::now(),
        due: Instant::now(),
        open: None,
    };
    thread::scope(|threads| {
        let (_open, closed) = channel();
        threads.spawn(move || {
            device::keep(&sides, device, &closed, |stands| {
                let _ = sound.send_event(Told::Sound(stands));
            });
        });
        events.run_app(&mut app)
    })?;
    Ok(app.panel.log().runs())
}
