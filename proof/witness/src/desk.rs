//! One of the person's two apps, in a process of its own. It prints what its window is told, a JSON line each. The left one has a second
//! window, for notes, that lies beneath and that they never use: whatever it is told, someone else brought about.
use crate::{
    NAMES, hands,
    plan::{NOTES, SIZE},
    story::now,
};
use serde_json::json;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{Window, WindowId},
};

struct Desk {
    name: String,
    at: (i32, i32),
    window: Option<Window>,
    notes: Option<Window>,
    pointer: (i32, i32),
    keys: ModifiersState,
    copies: u32,
}

fn say(what: &str) {
    println!("{}", json!({ "at": now(), "got": what }));
}

pub fn run(name: &str, x: i32, y: i32) -> Result<(), Box<dyn std::error::Error>> {
    let events = EventLoop::new()?;
    let raise = events.create_proxy();
    // Whoever opened it holds the other end, and a line from them puts the window on top. If they are killed it must go too: a window
    // that stays behind lies over the next test, and keeps their output open, so that a job waiting for its end never ends.
    std::thread::spawn(move || {
        for _ in std::io::stdin().lines().map_while(Result::ok) {
            raise.send_event(()).ok();
        }
        std::process::exit(0)
    });
    let mut desk = Desk { name: name.into(), at: (x, y), window: None, notes: None, pointer: (0, 0), keys: ModifiersState::empty(), copies: 0 };
    Ok(events.run_app(&mut desk)?)
}

impl Desk {
    /// Where the inside of the window begins on the screen.
    fn inside(&self) -> Option<(i32, i32)> {
        let w = self.window.as_ref()?;
        let p: LogicalPosition<f64> = w.inner_position().ok()?.to_logical(w.scale_factor());
        Some((p.x.round() as i32, p.y.round() as i32))
    }

    fn key(&mut self, code: KeyCode) {
        let command = if cfg!(target_os = "macos") { self.keys.super_key() } else { self.keys.control_key() };
        match (command, code) {
            (true, KeyCode::KeyC) => {
                self.copies += 1;
                let item = format!("{} {}", self.name, self.copies);
                hands::copy(&item);
                say(&format!("copy {item}"));
            }
            (true, KeyCode::KeyV) => say(&format!("paste {}", hands::paste())),
            _ => match hands::letter(code) {
                Some(c) if !command => say(&format!("key {}", hands::called(c))),
                _ => say(&format!("key {code:?}, command {command}")),
            },
        }
    }
}

impl ApplicationHandler for Desk {
    fn resumed(&mut self, on: &ActiveEventLoop) {
        let open = |what: &str, (x, y): (i32, i32), size: (i32, i32)| {
            let look = Window::default_attributes()
                .with_title(format!("The person's {} {what}", self.name))
                .with_inner_size(LogicalSize::new(size.0, size.1))
                .with_position(LogicalPosition::new(x, y))
                .with_resizable(false);
            on.create_window(look).map_err(|e| {
                say(&format!("no {what}: {e}"));
                on.exit();
            })
        };
        // The one opened last is on top.
        if self.name == NAMES[0] {
            self.notes = open("notes", NOTES, SIZE).ok();
        }
        self.window = open("window", self.at, SIZE).ok();
        if let Some((x, y)) = self.inside() {
            println!("{}", json!({ "at": now(), "inside": [x, y] }));
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, (): ()) {
        hands::raise();
    }

    fn window_event(&mut self, on: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.notes.as_ref().is_some_and(|n| n.id() == id) {
            match event {
                WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => say(&format!("in the notes: {:?}", event.physical_key)),
                WindowEvent::MouseInput { state: ElementState::Pressed, .. } => say("in the notes: a click"),
                WindowEvent::CloseRequested => say("in the notes: a request to close"),
                _ => {}
            }
            return;
        }
        match event {
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(code) = event.physical_key
                    && !matches!(code, KeyCode::SuperLeft | KeyCode::ControlLeft)
                {
                    self.key(code);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.keys = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.window.as_ref().map_or(1.0, Window::scale_factor);
                self.pointer = ((position.x / scale).round() as i32, (position.y / scale).round() as i32);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = self.pointer;
                say(&format!("{} {x},{y}", if state == ElementState::Pressed { "down" } else { "up" }));
            }
            WindowEvent::Focused(yes) => say(if yes { "focus" } else { "focus lost" }),
            WindowEvent::Moved(_) => {
                if let Some((x, y)) = self.inside() {
                    println!("{}", json!({ "at": now(), "inside": [x, y] }));
                }
            }
            WindowEvent::CloseRequested => {
                say("a request to close");
                on.exit();
            }
            _ => {}
        }
    }
}
