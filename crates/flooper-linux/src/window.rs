//! The window: keys and clicks become touches, and a frame of the panel is drawn on the pixels of the window, which
//! `softbuffer` shows.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant};

use clocked::Runner;
use scene::{Point, Time};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::canvas::Screen;
use crate::clocks::{Deadlines, Frame};
use crate::keyboards::{Ends, Midi, listen};
use crate::light;
use crate::panel::{Given, Microphone, Panel, Target, Touch};
use crate::paper::{Light, Paper, SIZE};
use crate::still::{Typesetter, beside};
use flooper::face::Spot;
use flooper::keyboard::Keyboards;
use flooper::log::{Instrument, Run};

/// The frame the window draws at least this often.
const FRAME: Duration = Duration::from_millis(16);

/// What a key means, parsed once where it arrives.
#[derive(Clone, Copy)]
enum Command {
    Press(Target),
    Quit,
}

fn command(key: &Key) -> Option<Command> {
    let press = |spot| Some(Command::Press(Target::Act(spot)));
    let choose = |plays| Some(Command::Press(Target::Choose(plays)));
    match key.as_ref() {
        Key::Named(NamedKey::Space | NamedKey::Enter) => press(Spot::Disc),
        Key::Character("s" | "S") => press(Spot::Stop),
        Key::Character("u" | "U") => press(Spot::Layer),
        Key::Character("c" | "C") => press(Spot::Corner),
        Key::Named(NamedKey::ArrowLeft) => choose(Instrument::Microphone),
        Key::Named(NamedKey::ArrowRight) => choose(Instrument::Strings),
        Key::Named(NamedKey::Escape) => Some(Command::Quit),
        _ => None,
    }
}

/// What the other threads tell the window.
#[derive(Clone, Copy)]
enum Told {
    Light(Light),
    Keyboards(Midi),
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
    microphone: Microphone,
    keyboards: Midi,
    frames: Runner<Frame>,
    deadlines: Arc<Deadlines>,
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
            microphone: self.microphone,
            keyboards: self.keyboards,
            missed: self.deadlines.missed(),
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
        match command(key) {
            Some(Command::Press(target)) => self.frame(Some(Touch::Key(target))),
            Some(Command::Quit) => event.exit(),
            None => {}
        }
    }
}

impl ApplicationHandler<Told> for App {
    fn user_event(&mut self, _: &ActiveEventLoop, told: Told) {
        match told {
            Told::Light(light) => self.light = light,
            Told::Keyboards(keyboards) => self.keyboards = keyboards,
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

/// Opens the window and runs it until it is closed; the sound card's callbacks run beside it, and what the keyboards say goes
/// into `hands`. Answers what was decided.
pub fn run(
    panel: Panel,
    typesetter: Typesetter,
    microphone: Microphone,
    hands: Ends,
    deadlines: Arc<Deadlines>,
) -> Result<Vec<Run>, winit::error::EventLoopError> {
    let events = EventLoop::with_user_event().build()?;
    let [desktop, keyboards] = [events.create_proxy(), events.create_proxy()];
    // A window that is closed has no use for either.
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
        microphone,
        keyboards: Midi::of(&Keyboards::default()),
        frames: Runner::new(Frame),
        deadlines,
        start: Instant::now(),
        due: Instant::now(),
        open: None,
    };
    events.run_app(&mut app)?;
    Ok(app.panel.log().runs())
}
