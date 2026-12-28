//! Keys, to this app and never to the system.

use engine::chord::Chord;
use engine::hands::{Answer, Moment};
use engine::view::{Control, Role};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP};

use crate::desk::Win;
use crate::session::Session;
use crate::{No, classic, desk, ears, focus, pages, typed};

struct Keys {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: VIRTUAL_KEY,
}

/// What a key is to the field with the cursor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Does {
    /// Nothing: it is for the whole window.
    Command,
    /// The cursor goes on to the next control.
    Leaves,
    /// The cursor or what is selected changes, and the text doesn't.
    Moves,
    Edits,
}

impl Keys {
    /// `lines`: the field takes more than one, so Return and Tab are text to it.
    fn does(&self, lines: bool) -> Does {
        let edits = "ACVXYZ".bytes().any(|k| VIRTUAL_KEY(k.into()) == self.key);
        let letter = (0x30..=0x5A).contains(&self.key.0);
        if self.key == VK_RETURN && !lines
            || (VK_F1.0..=VK_F24.0).contains(&self.key.0)
            || (self.ctrl && !edits || self.alt && !self.ctrl) && letter
        {
            Does::Command
        } else if self.key == VK_TAB && !lines {
            Does::Leaves
        } else if OUTSIDE.contains(&self.key) && self.key != VK_DELETE
            || self.key == VK_ESCAPE
            || self.ctrl && !self.alt && [VK_A, VK_C].contains(&self.key)
        {
            Does::Moves
        } else {
            Does::Edits
        }
    }
}

const NAMED: [(&str, VIRTUAL_KEY); 14] = [
    ("return", VK_RETURN),
    ("tab", VK_TAB),
    ("space", VK_SPACE),
    ("delete", VK_DELETE),
    ("backspace", VK_BACK),
    ("escape", VK_ESCAPE),
    ("left", VK_LEFT),
    ("right", VK_RIGHT),
    ("up", VK_UP),
    ("down", VK_DOWN),
    ("home", VK_HOME),
    ("end", VK_END),
    ("pageup", VK_PRIOR),
    ("pagedown", VK_NEXT),
];
/// Keys a keyboard has twice; these are the ones outside the number pad.
const OUTSIDE: [VIRTUAL_KEY; 9] =
    [VK_DELETE, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT];

fn keys(chord: &Chord) -> Option<Keys> {
    let mut k = Keys { ctrl: chord.ctrl || chord.cmd, alt: chord.alt, shift: chord.shift, key: VK_SPACE };
    if let Some((_, key)) = NAMED.iter().find(|(name, _)| *name == chord.key) {
        k.key = *key;
    } else if let Some(n) = chord.key.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        k.key = VIRTUAL_KEY(VK_F1.0 + n.checked_sub(1)?);
    } else {
        let mut units = [0; 2];
        let [unit] = *chord.key.chars().next()?.encode_utf16(&mut units) else { return None };
        // SAFETY: takes a number. Where a character is depends on the keyboard in use.
        let at = unsafe { VkKeyScanW(unit) };
        if at == -1 {
            return None;
        }
        k.key = VIRTUAL_KEY(at as u16 & 0xFF);
        k.shift |= at & 0x100 != 0;
        k.ctrl |= at & 0x200 != 0;
        k.alt |= at & 0x400 != 0;
    }
    Some(k)
}

fn scan(key: VIRTUAL_KEY) -> u32 {
    // SAFETY: takes numbers.
    unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) }
}

pub(crate) fn press(
    s: &mut Session,
    windows: &[Win],
    chord: &Chord,
    at: Option<&Control>,
    until: Moment,
) -> Result<Answer, No> {
    let keys = keys(chord).ok_or(No::Cannot("this keyboard has no such key"))?;
    // These work Windows itself: another app, the Start menu, a closed window.
    let system = keys.alt && [VK_TAB, VK_ESCAPE, VK_F4, VK_SPACE].contains(&keys.key)
        || keys.ctrl && keys.key == VK_ESCAPE;
    if system {
        return Err(No::Cannot("those keys work Windows, not the app"));
    }
    if let Some(c) = at {
        s.same(c)?;
    }
    let does = keys.does(at.is_some_and(|c| c.role == Role::Area));
    if does == Does::Edits && typed::is_fresh(s) {
        return Err(No::WHOLE);
    }
    if s.focus(windows) != at.map(|c| c.id) {
        return Err(No::Changed);
    }
    if keys.key == VK_RETURN && !at.is_some_and(|c| c.in_page() || c.role == Role::Button) {
        s.sure_of_default()?;
    }
    let node = at.and_then(|c| s.nodes.get(&c.id)).cloned();
    if s.in_front() {
        // The keys would go to their list, or with the Alt they hold.
        if desk::choosing() {
            return Err(No::CHOOSING);
        }
        typed::before_key(s, node.as_ref(), does, until)?;
        if focus::is_elsewhere(s.worked) {
            return Err(No::THEIRS);
        }
        return send(&keys);
    }
    // A message can't say that Control or Shift is held.
    let plain = !keys.ctrl && !keys.alt && !keys.shift;
    if let Some(node) = node.as_ref().filter(|n| n.control.in_page() && plain)
        && let Some(browser) = pages::browser_of(node, windows)
    {
        // It takes keys for whatever has the page's focus.
        if pages::focus(s.pid, node, until)? == Answer::Silent {
            return Ok(Answer::Silent);
        }
        return if post(&keys, browser) { Ok(Answer::Shown) } else { Err(No::Gone) };
    }
    let Some(node) = node.filter(|n| plain && classic::sort(n).is_some()) else { return Err(No::Front) };
    typed::before_key(s, Some(&node), does, until)?;
    if post(&keys, node.window) { Ok(Answer::Shown) } else { Err(No::Front) }
}

/// To one control, in the background.
fn post(keys: &Keys, to: isize) -> bool {
    let outside = u32::from(OUTSIDE.contains(&keys.key));
    let how = 1 | (scan(keys.key) & 0xFF) << 16 | outside << 24;
    // Once it is down it is pressed, whatever becomes of the rest.
    let down = desk::post(to, WM_KEYDOWN, keys.key.0.into(), how as isize);
    if down {
        desk::post(to, WM_KEYUP, keys.key.0.into(), (how | 0xC000_0000) as i32 as isize);
    }
    down
}

/// To whatever is in front: the caller has just seen that it is the right app.
fn send(keys: &Keys) -> Result<Answer, No> {
    let one = |key: VIRTUAL_KEY, up: bool| {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        if OUTSIDE.contains(&key) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        let ki = KEYBDINPUT {
            wVk: key,
            wScan: scan(key) as u16,
            dwFlags: flags,
            time: 0,
            dwExtraInfo: ears::OURS,
        };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
    };
    let held = [(keys.ctrl, VK_CONTROL), (keys.alt, VK_MENU), (keys.shift, VK_SHIFT)];
    let held: Vec<VIRTUAL_KEY> = held.into_iter().filter(|h| h.0).map(|h| h.1).collect();
    let mut all: Vec<INPUT> = held.iter().map(|k| one(*k, false)).collect();
    all.extend([one(keys.key, false), one(keys.key, true)]);
    all.extend(held.iter().rev().map(|k| one(*k, true)));
    // SAFETY: the list is passed with the size of what is in it.
    let sent = unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
    match sent as usize {
        0 => Err(No::Cannot("Windows blocked the keys")),
        some if some == all.len() => Ok(Answer::Shown),
        some => {
            // What went down goes up again, or the person's next key comes with our Control.
            let up = &all[owed(all.len(), some)..];
            // SAFETY: as above.
            unsafe { SendInput(up, size_of::<INPUT>() as i32) };
            Ok(Answer::Silent)
        }
    }
}

/// Where the releases that are still owed begin, if only so many were sent. The keys go up in the opposite order
/// to the one they went down in.
fn owed(all: usize, sent: usize) -> usize {
    sent.max(all - sent)
}

#[cfg(test)]
#[path = "../tests/unit/keys.rs"]
mod tests;
