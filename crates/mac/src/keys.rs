//! Keys for one app. They are handed to its process and never go through the keyboard, so none can land in
//! another app or in the system.

use std::collections::HashMap;
use std::sync::mpsc;

use block2::RcBlock;
use engine::chord::Chord;
use engine::hands::{Answer, Moment};
use engine::view::Control;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID};
use objc2_foundation::NSOperationQueue;

use crate::act::No;
use crate::ax::El;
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

/// Where each character is on the keyboard in use. macOS tells it only to the main thread. Empty if that is
/// busy or it can't be told.
fn layout() -> HashMap<char, Key> {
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
            match (layout().get(&letter), chord.commands()) {
                (Some(&(code, shift)), _) => (code, shift, Some(letter)),
                // It isn't on this keyboard, so it is only written.
                (None, false) => (0, false, Some(letter)),
                (None, true) => return Err(No::Cannot("this keyboard has no such key")),
            }
        }
    };
    if is_for_a_dialog(s, chord, until)? {
        return Err(No::Cannot(
            "a file window or a dialog is open, and these keys could reach the window behind it. Use what the dialog shows",
        ));
    }
    let front = front::has(s.pid);
    if at.is_none() && !front {
        // What has the cursor counts only there.
        return Err(No::Front);
    }
    let focus = s.app.get("AXFocusedUIElement", until);
    let focus: Option<El> = match focus {
        Ok(value) => value.element(),
        Err(crate::ax::Lost::Nothing) => None,
        Err(lost) => return Err(lost.into()),
    };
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
    if let Some(el) = &focus {
        crate::files::no_name(s, el, until)?;
    }
    // Behind another app only a page hears them, and a page has no menu that a command could be meant for.
    let page = at.is_some_and(|c| c.place.is_page());
    if !front && (!page || chord.commands()) {
        return Err(No::Front);
    }
    if front && El::typed_into(until) != Some(s.pid) {
        return Err(No::Changed);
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
    s.files.same(until)?;
    send(s.pid, code, held, letter.as_deref())?;
    Ok(Answer::Told)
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
mod tests {
    use engine::view::Role;

    use super::*;

    #[test]
    fn a_key_that_changes_text_wants_a_field_and_never_a_password() {
        let of = |role, secure| Control { role, secure, ..Control::default() };
        let (field, secret, group) = (of(Role::Field, false), of(Role::Field, true), of(Role::Group, false));
        let may = |key: &str, at| may_go(&Chord::parse(key).unwrap(), at);
        for key in "a space delete cmd+v ctrl+y".split(' ') {
            for none in [None, Some(&group)] {
                assert!(matches!(may(key, none), Err(No::Front)), "{key} is judged again in front");
            }
            assert!(may(key, Some(&field)).is_ok());
        }
        for key in "ctrl+h ctrl+d ctrl+k ctrl+o ctrl+t ctrl+' ctrl+/".split(' ') {
            for none in [None, Some(&group), Some(&secret)] {
                assert!(matches!(may(key, none), Err(No::Cannot(_))), "{key} is refused, and says why");
            }
            assert!(may(key, Some(&field)).is_ok());
        }
        assert!(matches!(may("ctrl+y", Some(&secret)), Err(No::Cannot(_))));
        for key in "escape return tab left cmd+s cmd+k cmd+o ctrl+a ctrl+e ctrl+n".split(' ') {
            assert!(
                [None, Some(&group), Some(&secret)].iter().all(|at| may(key, *at).is_ok()),
                "{key} goes on"
            );
        }
    }

    #[test]
    fn every_key_with_a_name_has_a_number() {
        let names = "return tab space delete backspace escape left right up down home end pageup pagedown";
        for name in names.split(' ').map(str::to_owned).chain((1..=20).map(|n| format!("f{n}"))) {
            assert!(Chord::parse(&name).is_ok() && named(&name).is_some(), "{name}");
        }
        assert_eq!((named("s"), named("f21"), named("f0")), (None, None, None));
    }
}
