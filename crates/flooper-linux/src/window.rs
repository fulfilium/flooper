//! The window: keys and clicks become presses, a frame of the panel is drawn on a pixmap, and the pixmap is shown with
//! `softbuffer`.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clocked::Runner;
use scene::Typesetter;
use scene::{Point, Time};
use softbuffer::{Context, Surface};
use tiny_skia::PixmapMut;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::canvas::Skia;
use crate::font::Pixels;
use crate::panel::{Drawn, Look, Panel, SIZE};
use flooper::clocks::{Deadlines, Frame, Typing};
use flooper::log::Press;

/// How far one press of an arrow key moves the gain.
const STEP: f32 = 0.1;

/// The frame the window draws at least this often.
const FRAME: Duration = Duration::from_millis(16);

/// How many pixels the window has for each point of the panel.
#[allow(clippy::cast_precision_loss)]
fn scale(window: &Window) -> f32 {
    window.inner_size().width as f32 / SIZE.0
}

/// What a key means, parsed once where it arrives.
#[derive(Clone, Copy)]
enum Command {
    Press(Press),
    Louder,
    Quieter,
    Quit,
}

fn command(key: &Key) -> Option<Command> {
    match key.as_ref() {
        Key::Character("r" | "R") => Some(Command::Press(Press::Record)),
        Key::Character("s" | "S") => Some(Command::Press(Press::Stop)),
        Key::Character("o" | "O") => Some(Command::Press(Press::Overdub)),
        Key::Character("p" | "P") => Some(Command::Press(Press::Play)),
        Key::Named(NamedKey::ArrowUp) => Some(Command::Louder),
        Key::Named(NamedKey::ArrowDown) => Some(Command::Quieter),
        Key::Named(NamedKey::Escape) => Some(Command::Quit),
        _ => None,
    }
}

/// The window, its surface and what it keeps between events.
struct Open {
    window: Arc<Window>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    pointer: Point,
    last: Drawn,
    titled: Instant,
}

struct App {
    panel: Panel,
    typesetter: Typesetter<Typing, Pixels, 8>,
    frames: Runner<Frame>,
    typing: Runner<Typing>,
    deadlines: Arc<Deadlines>,
    start: Instant,
    open: Option<Open>,
}

impl App {
    /// One tick of the frame clock, with a press if one came, drawn onto the surface.
    fn frame(&mut self, key: Option<Press>, pointer: Option<Point>) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let now =
            Time::from_nanos(u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX));
        let look = Look { now, key, pointer };
        open.last = self.frames.step(&mut self.panel, look);
        self.typing.step(&mut self.typesetter, ());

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
        let mut bytes = vec![0_u8; 4 * buffer.len()];
        if let Some(mut pixmap) = PixmapMut::from_bytes(&mut bytes, width.get(), height.get()) {
            pixmap.fill(tiny_skia::Color::from_rgba8(0x1b, 0x1b, 0x1b, 0xff));
            self.panel
                .paint(&mut Skia::new(&mut pixmap, scale(&open.window)));
        }
        for (pixel, rgba) in buffer.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *pixel = u32::from(rgba[0]) << 16 | u32::from(rgba[1]) << 8 | u32::from(rgba[2]);
        }
        if buffer.present().is_err() {
            return;
        }
        if open.titled.elapsed() >= Duration::from_secs(1) {
            open.titled = Instant::now();
            open.window.set_title(&format!(
                "flooper: {} blocks, {} missed",
                self.deadlines.blocks(),
                self.deadlines.missed()
            ));
        }
    }

    fn pressed(&mut self, event: &ActiveEventLoop, key: &Key) {
        let gain = self
            .open
            .as_ref()
            .map_or(1.0, |open| open.last.seen.reading.state.gain);
        match command(key) {
            Some(Command::Press(press)) => self.frame(Some(press), None),
            Some(Command::Louder) => {
                self.frame(Some(Press::Gain((gain + STEP).min(2.0))), None);
            }
            Some(Command::Quieter) => {
                self.frame(Some(Press::Gain((gain - STEP).max(0.0))), None);
            }
            Some(Command::Quit) => event.exit(),
            None => {}
        }
    }
}

impl ApplicationHandler for App {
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
                    last: Drawn {
                        seen: flooper::sound::Seen::REST,
                        sent: crate::panel::Sent::Nothing,
                    },
                    titled: Instant::now(),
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
            WindowEvent::RedrawRequested => self.frame(None, None),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        repeat: false,
                        ..
                    },
                ..
            } => self.pressed(event, &logical_key),
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(open) = self.open.as_mut() {
                    let scale = scale(&open.window);
                    #[allow(clippy::cast_possible_truncation)]
                    let (x, y) = (position.x as f32, position.y as f32);
                    open.pointer = Point {
                        x: x / scale,
                        y: y / scale,
                    };
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let pointer = self.open.as_ref().map(|open| open.pointer);
                self.frame(None, pointer);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event: &ActiveEventLoop) {
        event.set_control_flow(ControlFlow::WaitUntil(Instant::now() + FRAME));
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
    }
}

/// Opens the window and runs it until it is closed; the sound card's callbacks and the writer's thread run beside it.
pub fn run(
    panel: Panel,
    typesetter: Typesetter<Typing, Pixels, 8>,
    deadlines: Arc<Deadlines>,
) -> Result<(), winit::error::EventLoopError> {
    let mut app = App {
        panel,
        typesetter,
        frames: Runner::new(Frame),
        typing: Runner::new(Typing),
        deadlines,
        start: Instant::now(),
        open: None,
    };
    EventLoop::new()?.run_app(&mut app)
}
