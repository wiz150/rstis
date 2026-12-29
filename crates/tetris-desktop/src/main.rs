//! Entry point: winit window, softbuffer frame loop and input routing.

mod app;
mod highscore;
mod input;
mod render;

use std::sync::Arc;
use std::time::{Duration, Instant};

use rwh6::{HasDisplayHandle, HasWindowHandle};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::input::Key as KeyAction;

const WIDTH: u32 = 900;
const HEIGHT: u32 = 640;
const FRAME: Duration = Duration::from_millis(16);

struct Runner {
    app: app::GameApp,
    context: Option<Context>,
    surface: Option<Surface>,
    window: Option<Arc<Window>>,
    last: Instant,
    next_frame: Instant,
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, elwt: &ActiveEventLoop) {
        let attributes = WindowAttributes::default()
            .with_title("rustris")
            .with_inner_size(LogicalSize::new(WIDTH as f64, HEIGHT as f64));
        let window = Arc::new(
            elwt.create_window(attributes)
                .expect("gagal membuat window"),
        );
        let raw_display = to5_display(window.display_handle().expect("display").as_raw());
        let raw_window = to5_window(
            window
                .window_handle()
                .map(|h| h.as_raw())
                .expect("window handle"),
        );
        let context = unsafe { Context::from_raw(raw_display) }.expect("gagal membuat context");
        let mut surface =
            unsafe { Surface::from_raw(&context, raw_window) }.expect("gagal membuat surface");
        let size = window.inner_size();
        let _ = surface.resize(
            std::num::NonZeroU32::new(size.width).unwrap(),
            std::num::NonZeroU32::new(size.height).unwrap(),
        );

        self.context = Some(context);
        self.window = Some(window);
        self.surface = Some(surface);
        self.next_frame = Instant::now() + FRAME;
        elwt.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }

    fn window_event(&mut self, elwt: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => elwt.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(surface), Some(w), Some(h)) = (
                    self.surface.as_mut(),
                    std::num::NonZeroU32::new(size.width),
                    std::num::NonZeroU32::new(size.height),
                ) {
                    let _ = surface.resize(w, h);
                }
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent {
                    state, logical_key, ..
                },
                ..
            } => {
                if let Some(key) = map_key(logical_key) {
                    if state == ElementState::Pressed {
                        self.app.on_press(key);
                    } else {
                        self.app.on_release(key);
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, elwt: &ActiveEventLoop) {
        let (Some(surface), Some(window)) = (self.surface.as_mut(), self.window.as_ref()) else {
            return;
        };

        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64().min(0.25);
        self.last = now;
        self.app.update(dt);

        let size = window.inner_size();
        let mut buffer = match surface.buffer_mut() {
            Ok(buffer) => buffer,
            Err(_) => return,
        };
        render::draw(
            &mut buffer[..],
            size.width,
            size.height,
            self.app.game(),
            self.app.high_score(),
        );
        let _ = buffer.present();

        self.next_frame = now + FRAME;
        elwt.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

/// softbuffer 0.3.4 speaks raw-window-handle 0.5 while winit 0.30 speaks 0.6;
/// convert the raw handles at the boundary instead of pinning an old winit.
fn to5_display(raw: rwh6::RawDisplayHandle) -> rwh05::RawDisplayHandle {
    use rwh05::{
        RawDisplayHandle as R5, WaylandDisplayHandle as W5, XcbDisplayHandle as C5,
        XlibDisplayHandle as X5,
    };
    use rwh6::RawDisplayHandle as R6;

    match raw {
        R6::Xlib(h) => {
            let mut out = X5::empty();
            out.display = h
                .display
                .map(|p| p.as_ptr())
                .unwrap_or(std::ptr::null_mut());
            R5::Xlib(out)
        }
        R6::Xcb(h) => {
            let mut out = C5::empty();
            out.connection = h
                .connection
                .map(|p| p.as_ptr())
                .unwrap_or(std::ptr::null_mut());
            R5::Xcb(out)
        }
        R6::Wayland(h) => {
            let mut out = W5::empty();
            out.display = h.display.as_ptr();
            R5::Wayland(out)
        }
        _ => R5::Xlib(X5::empty()),
    }
}

fn to5_window(raw: rwh6::RawWindowHandle) -> rwh05::RawWindowHandle {
    use rwh05::{
        RawWindowHandle as R5, WaylandWindowHandle as W5, XcbWindowHandle as C5,
        XlibWindowHandle as X5,
    };
    use rwh6::RawWindowHandle as R6;

    match raw {
        R6::Xlib(h) => {
            let mut out = X5::empty();
            out.window = h.window;
            out.visual_id = h.visual_id;
            R5::Xlib(out)
        }
        R6::Xcb(h) => {
            let mut out = C5::empty();
            out.window = h.window.get();
            out.visual_id = h.visual_id.map(|v| v.get()).unwrap_or(0);
            R5::Xcb(out)
        }
        R6::Wayland(h) => {
            let mut out = W5::empty();
            out.surface = h.surface.as_ptr();
            R5::Wayland(out)
        }
        _ => R5::Xlib(X5::empty()),
    }
}

fn map_key(key: Key) -> Option<KeyAction> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(KeyAction::Left),
        Key::Named(NamedKey::ArrowRight) => Some(KeyAction::Right),
        Key::Named(NamedKey::ArrowUp) => Some(KeyAction::RotateCW),
        Key::Named(NamedKey::ArrowDown) => Some(KeyAction::SoftDrop),
        Key::Named(NamedKey::Space) => Some(KeyAction::HardDrop),
        Key::Named(NamedKey::Escape) => Some(KeyAction::Pause),
        Key::Character(ch) => match ch.as_str() {
            "a" | "A" => Some(KeyAction::Left),
            "d" | "D" => Some(KeyAction::Right),
            "x" | "X" => Some(KeyAction::RotateCW),
            "z" | "Z" => Some(KeyAction::RotateCCW),
            "s" | "S" => Some(KeyAction::SoftDrop),
            "c" | "C" => Some(KeyAction::Hold),
            "p" | "P" => Some(KeyAction::Pause),
            "r" | "R" => Some(KeyAction::Restart),
            " " => Some(KeyAction::HardDrop),
            _ => None,
        },
        _ => None,
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("gagal membuat event loop");
    let mut runner = Runner {
        app: app::GameApp::new(),
        context: None,
        surface: None,
        window: None,
        last: Instant::now(),
        next_frame: Instant::now() + FRAME,
    };

    event_loop
        .run_app(&mut runner)
        .expect("event loop berhenti");
}
