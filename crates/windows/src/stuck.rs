//! A button that is down because of us, though nobody's finger is on it any more.
//!
//! A press of the person's that was held back for a moment arrives as ours. Its release goes the same way or passes by
//! itself. Should it get lost, whoever's fault that is, the system would take the button for pressed until the next
//! click, and drag whatever the pointer passes. So each such press is watched until the system has its release. If
//! their finger has gone up, which raw input tells whatever a hook has done, and the release doesn't come, it is sent.

use std::fs::File;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::{clicks, ears, lock, quirks, touch};

struct Press {
    /// As it was sent, so it names the button itself, not the one it stands for.
    how: MOUSE_EVENT_FLAGS,
    data: u32,
    /// When theirs came, and when ours was sent, in the system's milliseconds.
    theirs: u64,
    ours: u64,
    /// Since when their finger is known to be up while the system has the button down.
    alone: Option<u64>,
}

static DOWN: Mutex<Vec<Press>> = Mutex::new(Vec::new());
/// For the tests: a release after such a press is lost on purpose.
pub(crate) static LOSES: AtomicBool = AtomicBool::new(false);
/// For the tests: where it is written down what became of each part of the person's clicks.
pub(crate) static NOTES: Mutex<Option<File>> = Mutex::new(None);

pub(crate) fn note(words: impl FnOnce() -> String) {
    if let Some(file) = lock(&NOTES).as_mut() {
        let _ = writeln!(file, "{} {}", ears::tick(), words());
    }
}

/// The key that stands for the button, the bit with which raw input says that it went down, and how it goes up.
fn button(how: MOUSE_EVENT_FLAGS, data: u32) -> Option<(VIRTUAL_KEY, u32, MOUSE_EVENT_FLAGS)> {
    Some(match how {
        MOUSEEVENTF_LEFTDOWN => (VK_LBUTTON, 0x1, MOUSEEVENTF_LEFTUP),
        MOUSEEVENTF_RIGHTDOWN => (VK_RBUTTON, 0x4, MOUSEEVENTF_RIGHTUP),
        MOUSEEVENTF_MIDDLEDOWN => (VK_MBUTTON, 0x10, MOUSEEVENTF_MIDDLEUP),
        MOUSEEVENTF_XDOWN if data == 1 => (VK_XBUTTON1, 0x40, MOUSEEVENTF_XUP),
        MOUSEEVENTF_XDOWN => (VK_XBUTTON2, 0x100, MOUSEEVENTF_XUP),
        _ => return None,
    })
}

/// A part of a click was sent. `time` is when theirs came, by the system's shorter clock.
pub(crate) fn sent(how: MOUSE_EVENT_FLAGS, data: u32, time: u32) {
    if button(how, data).is_none() {
        return;
    }
    let ours = ears::tick();
    let theirs = ours - u64::from((ours as u32).wrapping_sub(time));
    let mut all = lock(&DOWN);
    all.push(Press { how, data, theirs, ours, alone: None });
    if all.len() == 1 {
        drop(std::thread::spawn(watch));
    }
}

/// Whether this release is one to lose.
pub(crate) fn loses() -> bool {
    LOSES.load(SeqCst) && !lock(&DOWN).is_empty()
}

fn watch() {
    loop {
        std::thread::park_timeout(quirks::UNANNOUNCED);
        let busy = clicks::sending();
        let mut owed = Vec::new();
        let mut all = lock(&DOWN);
        all.retain_mut(|press| {
            let now = ears::tick();
            let Some((key, bit, up)) = button(press.how, press.data) else { return false };
            // SAFETY: takes a key's number.
            if unsafe { GetAsyncKeyState(key.0.into()) } >= 0 {
                // What was just sent may not be there yet.
                return now - press.ours < quirks::CLICK.as_millis() as u64;
            }
            if busy || !touch::let_go_since(bit, press.theirs) {
                press.alone = None;
                return true;
            }
            let alone = *press.alone.get_or_insert(now);
            if now - alone >= quirks::STUCK.as_millis() as u64 {
                press.alone = None;
                owed.push(clicks::input(up, 0, 0, press.data, 0));
            }
            true
        });
        let over = all.is_empty();
        drop(all);
        owed.clear();
        if !owed.is_empty() {
            note(|| format!("their finger is up and the button isn't: {} let go", owed.len()));
            // SAFETY: the inputs are passed with their size.
            unsafe { SendInput(&owed, size_of::<INPUT>() as i32) };
        }
        if over {
            return;
        }
    }
}
