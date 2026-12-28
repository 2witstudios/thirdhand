//! The person's hands and eyes: keys and pointer sent as hardware sends them, and what is in front, open and copied.
use winit::keyboard::KeyCode;

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
pub use system::{clipboard_changes, copy, first_in_line, front, key, may_send, mouse, name, paste, pointer, raise, windows};

/// What lies on the screen.
#[derive(Default)]
pub struct Lying {
    /// The app with a menu open.
    pub menu: Option<String>,
    /// The app with a window over one of the person's own.
    pub cover: Option<String>,
    /// The person's own windows, front to back: whose, and how far down the screen.
    pub own: Vec<(u32, i32)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mouse {
    Move,
    Down,
    /// Moving with the button held.
    Drag,
    Up,
}

/// Each letter with its key on a US keyboard, and the Mac's number for it. Windows numbers them by the letter.
pub const KEYS: [(char, KeyCode, u16); 29] = [
    ('a', KeyCode::KeyA, 0), ('b', KeyCode::KeyB, 11), ('c', KeyCode::KeyC, 8), ('d', KeyCode::KeyD, 2), ('e', KeyCode::KeyE, 14),
    ('f', KeyCode::KeyF, 3), ('g', KeyCode::KeyG, 5), ('h', KeyCode::KeyH, 4), ('i', KeyCode::KeyI, 34), ('j', KeyCode::KeyJ, 38),
    ('k', KeyCode::KeyK, 40), ('l', KeyCode::KeyL, 37), ('m', KeyCode::KeyM, 46), ('n', KeyCode::KeyN, 45), ('o', KeyCode::KeyO, 31),
    ('p', KeyCode::KeyP, 35), ('q', KeyCode::KeyQ, 12), ('r', KeyCode::KeyR, 15), ('s', KeyCode::KeyS, 1), ('t', KeyCode::KeyT, 17),
    ('u', KeyCode::KeyU, 32), ('v', KeyCode::KeyV, 9), ('w', KeyCode::KeyW, 13), ('x', KeyCode::KeyX, 7), ('y', KeyCode::KeyY, 16),
    ('z', KeyCode::KeyZ, 6), (' ', KeyCode::Space, 49), ('\r', KeyCode::Enter, 36), ('\t', KeyCode::Tab, 48),
];

/// What a key is called in a report.
pub fn called(c: char) -> String {
    match c {
        '\r' => "Return".into(),
        '\t' => "Tab".into(),
        c => c.into(),
    }
}

pub fn letter(code: KeyCode) -> Option<char> {
    KEYS.iter().find(|k| k.1 == code).map(|k| k.0)
}
