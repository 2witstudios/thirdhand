//! Keys for one app. They are handed to its process and never go through the keyboard, so none can land in
//! another app or in the system.

use std::collections::BTreeMap;
use std::sync::mpsc;

use block2::RcBlock;
use engine::chord::Chord;
use engine::hands::{Answer, Moment};
use engine::view::Control;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID};
use objc2_foundation::NSOperationQueue;

use crate::act::{No, OPENS_A_MENU};
use crate::ax::{El, Lost};
use crate::panels::{self, Sent};
use crate::quirks::{CMD, CTRL};
use crate::session::Session;
use crate::{front, quirks};

/// The number of a key that has a name. These are where they are on every keyboard.
pub(crate) fn named(key: &str) -> Option<u16> {
    /// f1 to f20.
    const FUNCTION: [u16; 20] =
        [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90];
    Some(match key {
        "return" => 36,
        "tab" => 48,
        "space" => 49,
        // What a Mac's keyboard calls delete is the same key.
        "backspace" | "delete" => 51,
        "escape" => 53,
        "home" => 115,
        "pageup" => 116,
        "end" => 119,
        "pagedown" => 121,
        "left" => 123,
        "right" => 124,
        "down" => 125,
        "up" => 126,
        _ => *FUNCTION.get(key.strip_prefix('f')?.parse::<usize>().ok()?.checked_sub(1)?)?,
    })
}

/// Whether this may be meant for a dialog, so that it mustn't be done to the window behind. Copying and the like go
/// to where the cursor is.
pub(crate) fn is_for_a_dialog(s: &Session, chord: &Chord, until: Moment) -> Result<bool, No> {
    let edits =
        chord.cmd && !chord.ctrl && !chord.alt && ["a", "c", "v", "x", "z"].contains(&chord.key.as_str());
    Ok(chord.commands() && !edits && s.in_dialog(until)?)
}

/// In every text field of a Mac these with ctrl put in text or take some out, by the system's own list (AppKit's StandardKeyBinding.dict,
/// macOS 27.2). The engine knows only y for such.
const EDITS: [&str; 9] = ["h", "d", "k", "o", "t", "y", "'", "\"", "/"];

/// With the cursor on it, a browser's own list opens by these, whatever is held; by f4 only in Chrome (run 52607122966). Letters
/// choose in it while it is shut.
const OPENS: [&str; 4] = ["up", "down", "space", "f4"];

/// Whether this may go at all to what has the cursor, if that is known. One that puts in text or takes some out and has no field is judged
/// again in front, once it is seen what has the cursor there. The others that do so the engine would offer again and again.
fn may_go(chord: &Chord, at: Option<&Control>) -> Result<(), No> {
    let edits = chord.ctrl && EDITS.contains(&chord.key.as_str());
    if edits && at.is_some_and(|c| c.secure) {
        return Err(No::Cannot("it holds a password, and this key can change it"));
    }
    match at {
        Some(c) if c.role.acts() => Ok(()),
        _ if chord.puts() => Err(No::Front),
        _ if edits => Err(No::Cannot(
            "it changes text, and no control is known to have the cursor. Click the field first, then press it",
        )),
        _ => Ok(()),
    }
}

/// A key of the person's keyboard, and whether shift has to be held.
type Key = (u16, bool);

/// What each key writes, with cmd, ctrl or neither, with shift or not, and by its number.
type Layout = BTreeMap<(u32, bool, u16), char>;

/// The key for a character. Many keyboards have other letters while cmd is held, and an app goes by those: on "Dvorak -
/// QWERTY ⌘" the key that writes K is cmd+V, and so is М on a Russian one. What was judged has to be what the app hears, or
/// cmd+K pastes. With ctrl an app can go by the same letters or by the Control character, and those can be on other keys:
/// ctrl+Y is Control-Z on a Polish one. So a key that writes another one's isn't pressed.
fn key_for(layout: &Layout, letter: char, held: u32) -> Option<Key> {
    let find =
        |held| layout.iter().filter(move |(at, l)| at.0 == held && **l == letter).map(|(at, _)| (at.2, at.1));
    // Some have their place only without cmd, as + has. That counts for a key that cmd makes no other.
    let same = |key: &Key| {
        let alone = |held| layout.get(&(held, false, key.0));
        alone(CMD).is_none_or(|l| Some(l) == alone(0))
    };
    let own = |key: &Key| match layout.get(&(CTRL, key.1, key.0)).map(|l| u32::from(*l)) {
        _ if held != CTRL => true,
        Some(control @ 1..=31) if letter.is_ascii_lowercase() => control == u32::from(letter) & 31,
        // These are the letters'. The others belong to signs, on each keyboard to other ones.
        Some(1..=26) => false,
        // Some keyboards have none at all.
        _ => true,
    };
    find(held.min(CMD)).chain(find(0).filter(same)).find(own)
}

/// What the keyboard in use writes. macOS tells it only to the main thread. Empty if that is busy or it can't be told.
fn layout() -> Layout {
    let (tell, told) = mpsc::channel();
    let ask = RcBlock::new(move || drop(tell.send(quirks::layout())));
    // SAFETY: the block holds nothing but the sending end of a channel, which may go to another thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&ask) };
    told.recv_timeout(quirks::MAIN_THREAD).unwrap_or_default()
}

/// Presses them, where the permit says they land.
pub(crate) fn press(
    s: &mut Session,
    chord: &Chord,
    at: Option<&Control>,
    until: Moment,
) -> Result<Answer, No> {
    may_go(chord, at)?;
    // Before anything is looked at, since the main thread may be a while.
    let (code, shift, letter) = match named(&chord.key) {
        Some(code) => (code, false, None),
        None => {
            let letter = chord.key.chars().next().ok_or(No::Cannot("there is no such key"))?;
            let held = match (chord.ctrl, chord.cmd) {
                (true, _) => CTRL,
                (_, true) => CMD,
                _ => 0,
            };
            match (key_for(&layout(), letter, held), chord.commands()) {
                (Some((code, shift)), _) => (code, shift, Some(letter)),
                // It isn't on this keyboard, so it is only written.
                (None, false) => (0, false, Some(letter)),
                (None, true) => return Err(No::Cannot("this keyboard has no such key")),
            }
        }
    };
    if is_for_a_dialog(s, chord, until)? {
        // They could reach the window behind it.
        return Err(No::Cannot(panels::NOT_NOW));
    }
    let front = front::has(s.pid);
    if at.is_none() && !front {
        // What has the cursor counts only there.
        return Err(No::Front);
    }
    let focus = s.cursor(until)?;
    // Escape closes such a window, and changes nothing in it.
    let closes = chord.key == "escape" && !chord.commands();
    let page = at.is_some_and(Control::in_page);
    let goes = |s: &Session, on: Option<&El>| match closes {
        true => Ok(()),
        false => panels::may_go(s, on, page, Sent::by(chord), until),
    };
    goes(s, focus.as_ref())?;
    match (&focus, at) {
        (Some(el), Some(c)) => {
            if s.same(c, until)? != *el {
                return Err(No::Changed);
            }
        }
        (None, Some(_)) => return Err(No::Changed),
        // The permit was given knowing that nothing an agent can see has the cursor.
        (Some(el), None) => {
            if s.told(el, until)?.is_some_and(|c| c.secure || c.role.acts()) {
                return Err(No::Changed);
            }
        }
        (None, None) => {}
    }
    if let Some(el) =
        focus.as_ref().filter(|_| OPENS.contains(&&*chord.key) && at.is_none_or(|c| c.place.is_page()))
        && s.is_browsers_list(el, until)?
    {
        return Err(No::Cannot(OPENS_A_MENU));
    }
    // Behind another app only a page hears them, and a page has no menu that a command could be meant for.
    if !front && (!page || chord.commands()) {
        return Err(No::Front);
    }
    let mut held = CGEventFlags::empty();
    for (on, flag) in [
        (chord.cmd, CGEventFlags::MaskCommand),
        (chord.ctrl, CGEventFlags::MaskControl),
        (chord.alt, CGEventFlags::MaskAlternate),
        (chord.shift || shift, CGEventFlags::MaskShift),
    ] {
        if on {
            held |= flag;
        }
    }
    // With a command the app reads the key itself.
    let letter = letter
        .filter(|_| !chord.commands())
        .map(|l| if chord.shift { l.to_uppercase().collect() } else { l.to_string() });
    // All of that took a moment, in which a name can have been put into writing, or a page have brought a window for files.
    s.files.come(until)?;
    s.files.same(until)?;
    goes(s, focus.as_ref())?;
    if s.cursor(until)? != focus || front && El::typed_into(until) != Some(s.pid) {
        return Err(No::Changed);
    }
    send(s.pid, code, held, letter.as_deref())?;
    Ok(Answer::Told)
}

/// An app that couldn't say isn't one where nothing has the cursor.
pub(crate) fn known<T>(said: Result<Option<T>, Lost>) -> Result<Option<T>, No> {
    match said {
        Err(Lost::Nothing) => Ok(None),
        said => Ok(said?),
    }
}

/// Presses Escape in this app.
pub(crate) fn escape(pid: i32) -> bool {
    named("escape").is_some_and(|code| send(pid, code, CGEventFlags::empty(), None).is_ok())
}

/// Presses a key and lets go of it.
fn send(pid: i32, code: u16, held: CGEventFlags, writes: Option<&str>) -> Result<(), No> {
    // Of its own, so that what the person holds down meanwhile isn't added.
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let made = [true, false].map(|down| CGEvent::new_keyboard_event(source.as_deref(), code, down));
    let [Some(down), Some(up)] = made else { return Err(No::Cannot("macOS made no key press")) };
    for event in [&down, &up] {
        let event = Some(&**event);
        CGEvent::set_flags(event, CGEvent::flags(event) | held);
        if let Some(text) = writes {
            let units: Vec<u16> = text.encode_utf16().collect();
            // SAFETY: as many as there are, and they are copied.
            unsafe { CGEvent::keyboard_set_unicode_string(event, units.len() as _, units.as_ptr()) };
        }
        CGEvent::post_to_pid(pid, event);
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/keys.rs"]
mod tests;
