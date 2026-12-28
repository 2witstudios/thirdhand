//! The combination of keys that moves the focus to the question, from whatever app is in front. It answers
//! nothing, so it doesn't matter who pressed it.
//!
//! Control-Shift-Command-Space: without Option, so it writes no letter on any layout; without Control and Option
//! together, which are VoiceOver's; and Space is in the same place under the same name everywhere. That macOS
//! itself has no use for it is looked up on hosted Macs (`tests/question.rs`).

use crate::hotkeys::{COMMAND, CONTROL, HotKey, SHIFT};

/// What the person is told to press.
pub const KEYS: &str = "Control-Shift-Command-Space";
/// The same for the system: the key, and the three with it as Carbon counts them.
pub const SPACE: u32 = 49;
/// Command, Shift and Control.
pub const WITH: u32 = COMMAND | SHIFT | CONTROL;

/// The combination, for as long as this is kept. Nothing if the system won't have it.
pub(super) fn summons() -> Option<HotKey> {
    HotKey::new(SPACE, WITH, super::panel::focus)
}
