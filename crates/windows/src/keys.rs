//! Keys, to this app and never to the system.

use std::sync::Mutex;

use engine::chord::Chord;
use engine::hands::{Answer, Moment, Ticket, What};
use engine::view::{Control, Role};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, WM_KEYDOWN, WM_KEYUP};

use crate::desk::Win;
use crate::session::Session;
use crate::{No, bar, classic, clock, desk, ears, landed, lock, panels, person, quirks, uia};

struct Keys {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: VIRTUAL_KEY,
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
    (chord, ticket): (&Chord, Ticket),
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
    if bar::loses(s, at) {
        return Err(No::Cannot(bar::LOST));
    }
    // What a text key would go into is asked by the engine in front, and judged then. Before anything else: the app can come
    // forward at any moment.
    if at.is_none() && chord.puts() {
        let front = desk::front().filter(|_| s.in_front());
        s.sure(front.or(windows.first().map(|w| w.handle)).ok_or(No::Gone)?)?;
        return Err(No::Front);
    }
    let closes = keys.ctrl && [VK_W, VK_F4].contains(&keys.key);
    // As Ctrl+L does in a browser. Nothing that goes to what has the cursor does.
    let brings = chord.commands() && !chord.puts() && chord.key.chars().count() == 1;
    let whose = at.map_or("nothing told", |c| if c.in_page() { "the page" } else { "the app's own" });
    clock::trace(&format!("a key was judged for {whose}"));
    if let Some(front) = desk::front().filter(|_| s.in_front()) {
        s.sure(front)?;
        // An app that draws its own fields names its window alone, for a password too.
        if chord.puts() && !at.is_some_and(|c| c.role.acts()) {
            return Err(No::UNTOLD);
        }
    }
    if let Some(c) = at {
        s.same(c)?;
    }
    // Without a control it was judged by what was told instead: that something has the cursor which can't be shown.
    // From behind no such key goes, so there only the front is asked for.
    let judged = at.map(|c| c.id).or(s.told);
    if (at.is_some() || s.in_front()) && s.focus(windows) != judged {
        return Err(No::Changed);
    }
    if keys.key == VK_RETURN && !at.is_some_and(|c| c.in_page() || c.role == Role::Button) {
        s.sure_of_default()?;
    }
    if s.in_front() {
        // The keys would go to their list, or with the Alt they hold.
        if desk::choosing() {
            return Err(No::CHOOSING);
        }
        let front = desk::front().ok_or(No::Changed)?;
        s.sure(front)?;
        // To ask took a moment. A window only just coming forward isn't in front yet and would get the key, so that has to be over
        // first. The PC may be locked by then. In a window for files that look can wait too. So the cursor comes last.
        if !desk::answers(front, until) {
            return Err(No::Hung);
        }
        person::can_work(true)?;
        let open = desk::open().into_iter().flatten().map(|w| w as isize);
        let open: Vec<_> = open.filter(|w| desk::shown(*w)).collect();
        let cursor = bar::may(s, front, until)?;
        panels::may_press(s, front, None, chord, until)?;
        let lands = landed::before(s, at, front, chord, until);
        if s.focus(windows) != judged || !s.still(judged, chord.puts(), until) {
            clock::trace("the cursor has moved since the look");
            return Err(No::Changed);
        }
        s.sent(front, closes, cursor, brings);
        // While it answered all that, a window of its own that wants to come forward had to wait, and would now come with the key. So that
        // has its turn first. After it no app is asked: Windows names the cursor here, and the window in `send`.
        if !desk::answers(front, until) {
            return Err(No::Hung);
        }
        if s.focus(windows) != judged {
            return Err(No::Changed);
        }
        clock::trace("a key goes");
        let sent = send(s.pid, &keys, front, &open, until)?;
        if lands.is_none() && bar::browser(front) {
            landed::own(s.pid, chord);
        }
        return Ok(match lands {
            Some(lands) => lands.went(s.pid, ticket, sent),
            None => sent,
        });
    }
    // A message can't say that Control or Shift is held.
    let plain = !keys.ctrl && !keys.alt && !keys.shift;
    // Most apps don't say from behind where their cursor is. In front it is asked again whose the window is.
    let node = at.and_then(|c| s.nodes.get(&c.id)).cloned();
    let node = node.filter(|n| plain && classic::sort(n).is_some());
    let window = node.as_ref().map(|n| desk::root(n.window)).or(windows.first().map(|w| w.handle));
    let window = window.ok_or(No::Gone)?;
    s.sure(window)?;
    let Some(node) = node else { return Err(No::Front) };
    let to = classic::field(&node).map_or(node.window, |f| f.0);
    panels::may_press(s, window, Some(to), chord, until)?;
    s.sent(window, closes, None, brings);
    if !post(&keys, to) {
        return Err(No::Front);
    }
    Ok(Answer::Shown)
}

/// Whether the cursor is in a password field. Also if the control that has it doesn't say.
pub(crate) fn in_password(s: &Session, windows: &[Win]) -> bool {
    let focus = windows.first().and_then(|w| desk::focus_of(w.handle));
    if focus.is_some_and(desk::hides_text) {
        return true;
    }
    // Behind other apps only classic windows have a cursor, and those were just asked.
    s.in_front() && uia::focused().is_some_and(|e| e.secure())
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

/// To this window, as long as it is in front. Windows gives a key to whatever is in front when it hands it out, so that is
/// asked with everything else done, and nothing comes between but the sending itself. `open` is what was there before.
fn send(pid: u32, keys: &Keys, front: isize, open: &[isize], until: Moment) -> Result<Answer, No> {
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
    let since = ears::tick();
    // SAFETY: takes nothing.
    let now = || unsafe { GetForegroundWindow() }.0 as isize;
    if now() != front {
        clock::trace("something else is in front, so no key went");
        return Err(No::Changed);
    }
    // SAFETY: the list is passed with the size of what is in it.
    let sent = unsafe { SendInput(&all, size_of::<INPUT>() as i32) } as usize;
    // If the front has changed since, whoever came may have got it.
    let mut astray = now() != front;
    if sent == 0 {
        return Err(No::Cannot("Windows blocked the keys"));
    }
    if sent < all.len() {
        // What went down goes up again, or the person's next key comes with our Control.
        let up = &all[owed(all.len(), sent)..];
        // SAFETY: as above.
        unsafe { SendInput(up, size_of::<INPUT>() as i32) };
    }
    if !astray {
        // The app's thread takes it a moment later, and a window that is in front by then gets it, also if it is gone again.
        std::thread::park_timeout(quirks::TAKEN.min(clock::left(until)));
        came(now(), since);
        let other = |c: &(isize, u32, u64)| c.2 >= since && strayed((c.0, c.1), (front, pid), open);
        // The window that the key closed got it.
        astray = desk::shown(front) && lock(&CAME).iter().any(other);
    }
    if astray {
        ears::tell(pid, What::KeyAstray, clock::now());
    }
    Ok(if astray || sent < all.len() { Answer::Silent } else { Answer::Shown })
}

/// The last windows that were in front, by Windows' reports, their apps, and when.
static CAME: Mutex<Vec<(isize, u32, u64)>> = Mutex::new(Vec::new());

pub(crate) fn came(window: isize, at: u64) {
    let mut came = lock(&CAME);
    came.truncate(7);
    came.insert(0, (window, desk::app_of(window), at));
}

/// Whether a key for a window may have gone to another that is in front, each with its app. What the app opened with the key didn't get it.
fn strayed(now: (isize, u32), to: (isize, u32), open: &[isize]) -> bool {
    now.0 != to.0 && (now.1 != to.1 || open.contains(&now.0))
}

/// Where the releases that are still owed begin, if only so many were sent. The keys go up in the opposite order
/// to the one they went down in.
fn owed(all: usize, sent: usize) -> usize {
    sent.max(all - sent)
}

#[cfg(test)]
#[path = "../tests/unit/keys.rs"]
mod tests;
