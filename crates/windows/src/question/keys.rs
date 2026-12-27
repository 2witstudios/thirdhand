//! Answering without a mouse: the keys that lead to the question, and what each key does once there.
//!
//! The keys that lead there answer nothing. They bring the focus, and any program can press them in the
//! person's name while the person is typing elsewhere. So no key counts here until the last of them has
//! been let go in this window by a real keyboard. Without that, the focus goes back where it was.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::*;

use super::Pressed;
use super::plan::{Asking, NOT_YET};

/// How long the focus may be here without the person having been shown to have brought it.
pub(super) const UNCALLED: Duration = Duration::from_millis(1500);

/// The keys that lead to a question. Registered only while one stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Combination {
    held: HOT_KEY_MODIFIERS,
    key: VIRTUAL_KEY,
}

impl Combination {
    /// Reads keys as they are written: `ctrl+shift+f11`. Nothing for what can't be used. Ctrl and Alt
    /// together write letters on many keyboards, the Windows key is the system's, F12 the debugger's.
    pub fn read(text: &str) -> Option<Combination> {
        let text = text.trim().to_lowercase();
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop()?;
        let mut held = HOT_KEY_MODIFIERS(0);
        for part in parts {
            held |= match part {
                "ctrl" | "control" => MOD_CONTROL,
                "shift" => MOD_SHIFT,
                "alt" => MOD_ALT,
                _ => return None,
            };
        }
        let function = last.strip_prefix('f').and_then(|n| n.parse::<u16>().ok());
        let key = match (function, last.as_bytes()) {
            (Some(n), _) if (1..=24).contains(&n) && n != 12 => VK_F1.0 + n - 1,
            (None, [c]) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase().into(),
            _ => return None,
        };
        let both = held.contains(MOD_CONTROL) && held.contains(MOD_ALT);
        let writes = function.is_none() && !held.contains(MOD_CONTROL) && !held.contains(MOD_ALT);
        let closes = held == MOD_ALT && key == VK_F4.0;
        (held.0 != 0 && !both && !writes && !closes).then_some(Combination { held, key: VIRTUAL_KEY(key) })
    }

    /// As the person reads it.
    pub fn name(&self) -> String {
        let mut name = String::new();
        for (held, called) in [(MOD_CONTROL, "Ctrl+"), (MOD_ALT, "Alt+"), (MOD_SHIFT, "Shift+")] {
            name += if self.held.contains(held) { called } else { "" };
        }
        let key = self.key.0;
        match key.checked_sub(VK_F1.0).filter(|n| *n < 24) {
            Some(n) => _ = write!(name, "F{}", n + 1),
            None => name.extend(char::from_u32(key.into())),
        }
        name
    }
}

/// The number these keys have among this thread's.
const NUMBER: i32 = 2;

/// Keys that lead to this question for as long as this lives.
pub(super) struct Called(pub(super) Combination);

impl Called {
    /// The person's own choice if no other app has it, else the first that is free.
    pub(super) fn new(chosen: Option<&Combination>) -> Option<Called> {
        let usual = ["ctrl+shift+f11", "ctrl+shift+f10", "ctrl+shift+f9"];
        let mut all = chosen.cloned().into_iter().chain(usual.iter().filter_map(|k| Combination::read(k)));
        // SAFETY: numbers only. The keys are this thread's.
        let free = |k: &Combination| unsafe {
            RegisterHotKey(None, NUMBER, k.held | MOD_NOREPEAT, k.key.0.into()).is_ok()
        };
        all.find(free).map(Called)
    }
    pub(super) fn is(number: usize) -> bool {
        number == NUMBER as usize
    }
}

impl Drop for Called {
    fn drop(&mut self) {
        // SAFETY: a number only.
        let _ = unsafe { UnregisterHotKey(None, NUMBER) };
    }
}

/// What the keyboard has done here so far.
pub(super) struct Keys {
    /// The last of the keys that lead here.
    last: Option<VIRTUAL_KEY>,
    /// Since when this window has had the focus.
    pub(super) focused: Option<Instant>,
    /// The keys that lead here were pressed, by whomever.
    called: bool,
    /// The person's own hand let them go here.
    pub(super) theirs: bool,
    /// The button the focus is on.
    pub(super) on: usize,
    down: Option<usize>,
}

/// One key going down or up.
#[derive(Clone, Copy)]
pub(super) struct Stroke {
    pub(super) key: VIRTUAL_KEY,
    pub(super) down: bool,
    /// It was down before, so it may have been meant for another window.
    pub(super) held: bool,
    pub(super) shift: bool,
}

impl Keys {
    pub(super) fn new(last: Option<VIRTUAL_KEY>) -> Keys {
        Keys { last, focused: None, called: false, theirs: false, on: 0, down: None }
    }
    pub(super) fn call(&mut self) {
        self.called = true;
    }
    /// The focus came or went. Each time it comes, everything has to be shown anew.
    pub(super) fn focus(&mut self, here: bool) {
        (self.focused, self.theirs, self.on, self.down) = (here.then(Instant::now), false, 0, None);
        self.called &= here;
    }
    /// Whether the focus has been here too long without the person having brought it.
    pub(super) fn uncalled(&self) -> bool {
        !self.theirs && self.focused.is_some_and(|since| since.elapsed() > UNCALLED)
    }
}

impl Called {
    pub(super) fn last(&self) -> VIRTUAL_KEY {
        self.0.key
    }
}

impl Asking {
    /// A key here. `good` if a real keyboard made it, on a window that stands as it should. True if the
    /// focus went to another button.
    pub(super) fn stroke(&mut self, s: Stroke, good: bool) -> bool {
        let old = |since: Instant| since.elapsed() > NOT_YET;
        let keys = &mut self.keys;
        if !good {
            return false;
        }
        if !keys.theirs {
            keys.theirs = keys.called && keys.focused.is_some() && !s.down && Some(s.key) == keys.last;
            return false;
        }
        if !old(self.since) || !keys.focused.is_some_and(old) {
            keys.down = None;
            return false;
        }
        let many = self.buttons.len();
        let step = match s.key {
            VK_TAB if s.shift => many - 1,
            VK_TAB | VK_RIGHT | VK_DOWN => 1,
            VK_LEFT | VK_UP => many - 1,
            _ => 0,
        };
        match s.key {
            _ if step > 0 && s.down => {
                (keys.on, keys.down) = ((keys.on + step) % many, None);
                return true;
            }
            VK_SPACE if s.down && !s.held => keys.down = Some(keys.on),
            VK_SPACE if !s.down && keys.down.take() == Some(keys.on) => {
                self.answer = self.buttons.get(keys.on).map(|(.., is)| *is);
            }
            VK_ESCAPE | VK_RETURN if s.down && !s.held => self.answer = Some(Pressed::Dont),
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::plan::{Offer, plan};
    use super::*;

    fn stroke(key: VIRTUAL_KEY, down: bool) -> Stroke {
        Stroke { key, down, held: false, shift: false }
    }

    fn press(a: &mut Asking, key: VIRTUAL_KEY, good: bool) {
        a.stroke(stroke(key, true), good);
        a.stroke(stroke(key, false), good);
    }

    /// A question that has stood for long. The focus came by the keys for it, let go by a hand or not.
    fn asked(by_hand: bool) -> Asking {
        let mut a = plan("Let an agent do this in Mail?", "Click “Send”.", Offer::UntilClosed, Some(VK_F11));
        let long = Instant::now().checked_sub(NOT_YET * 2).unwrap();
        a.since = long;
        a.keys.call();
        a.keys.focus(true);
        a.keys.focused = Some(long);
        a.stroke(stroke(VK_F11, false), by_hand);
        a
    }

    #[test]
    fn every_answer_can_be_given_with_keys() {
        for (tabs, answer) in
            [(0, Pressed::Dont), (1, Pressed::Allow), (2, Pressed::UntilClosed), (3, Pressed::Dont)]
        {
            let mut a = asked(true);
            (0..tabs).for_each(|_| press(&mut a, VK_TAB, true));
            assert_eq!(a.answer, None, "moving answers nothing");
            press(&mut a, VK_SPACE, true);
            assert_eq!(a.answer, Some(answer));
        }
        let mut a = asked(true);
        a.stroke(Stroke { shift: true, ..stroke(VK_TAB, true) }, true);
        assert_eq!(a.keys.on, 2);
        // Return isn't the button's: it is a no wherever the focus is.
        for key in [VK_RETURN, VK_ESCAPE] {
            let mut a = asked(true);
            press(&mut a, VK_TAB, true);
            press(&mut a, key, true);
            assert_eq!(a.answer, Some(Pressed::Dont));
        }
    }

    #[test]
    fn no_key_counts_that_may_be_meant_for_another_window() {
        let all = |a: &mut Asking, good| {
            for k in [VK_TAB, VK_SPACE, VK_RETURN, VK_ESCAPE, VK_Y, VK_A] {
                press(a, k, good);
            }
            a.answer
        };
        assert_eq!(all(&mut asked(true), false), None, "made by a program");
        assert_eq!(all(&mut asked(false), true), None, "a program brought the focus, the person was typing");
        let mut a = asked(true);
        a.keys.focused = Some(Instant::now());
        assert_eq!(all(&mut a, true), None, "too soon");
        let mut a = asked(true);
        a.since = Instant::now();
        assert_eq!(all(&mut a, true), None, "it has only just been uncovered");
        // The focus went and came back without the keys for it.
        let mut a = asked(true);
        a.keys.focus(false);
        a.keys.focus(true);
        a.keys.focused = Instant::now().checked_sub(UNCALLED * 2);
        a.stroke(stroke(VK_F11, false), true);
        assert!(all(&mut a, true).is_none() && a.keys.uncalled());
        // Down before it came here, and let go here.
        let mut a = asked(true);
        a.stroke(Stroke { held: true, ..stroke(VK_SPACE, true) }, true);
        a.stroke(stroke(VK_SPACE, false), true);
        a.stroke(Stroke { held: true, ..stroke(VK_RETURN, true) }, true);
        assert_eq!(a.answer, None);
        // Begun on one button and ended on another.
        a.stroke(stroke(VK_SPACE, true), true);
        press(&mut a, VK_TAB, true);
        a.stroke(stroke(VK_SPACE, false), true);
        assert_eq!(a.answer, None);
    }

    #[test]
    fn keys_that_mean_something_else_cant_lead_here() {
        for (text, name) in [
            ("ctrl+shift+f11", "Ctrl+Shift+F11"),
            (" Shift + Control + Q ", "Ctrl+Shift+Q"),
            ("alt+shift+7", "Alt+Shift+7"),
            ("shift+f24", "Shift+F24"),
        ] {
            assert_eq!(Combination::read(text).unwrap().name(), name);
        }
        for text in [
            "",
            "f11",
            "q",
            "shift+q",
            "ctrl+alt+y",
            "ctrl+alt+shift+f9",
            "win+shift+q",
            "ctrl+f12",
            "alt+f4",
            "ctrl+f25",
            "ctrl+f0",
            "ctrl+",
            "ctrl+é",
            "ctrl+space",
            "ctrl+shift",
        ] {
            assert_eq!(Combination::read(text), None, "{text}");
        }
    }
}
