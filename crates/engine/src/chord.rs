//! Keys pressed together, such as `cmd+shift+s`.

use std::fmt;

/// Keys with a name longer than one character.
const NAMED: [&str; 14] = [
    "return",
    "tab",
    "space",
    "delete",
    "backspace",
    "escape",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
];

/// What a key does that opens nothing by itself: a letter looks for a name in a list, and a space presses a button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(missing_docs)]
pub enum Stays {
    Moves,
    Types,
    Takes,
}

/// One key, and the modifiers held with it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[allow(missing_docs)]
pub struct Chord {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// A lower-case character, or a name such as `return`, `left` or `f5`.
    pub key: String,
}

impl Chord {
    /// Reads `cmd+s`. On a keyboard without a command key, the platform takes it as Control.
    pub fn parse(text: &str) -> Result<Chord, String> {
        let mut chord = Chord::default();
        let text = text.trim().to_lowercase();
        // The plus key itself: "+", "cmd++".
        let (held, key) = match text.strip_suffix('+') {
            Some(rest) => (rest.strip_suffix('+').unwrap_or(rest), "+"),
            None => text.rsplit_once('+').unwrap_or(("", &text)),
        };
        for name in held.split('+').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "cmd" | "command" => chord.cmd = true,
                "ctrl" | "control" => chord.ctrl = true,
                "alt" | "opt" | "option" => chord.alt = true,
                "shift" => chord.shift = true,
                _ => return Err(format!("\"{name}\" isn't a key to hold; use cmd, ctrl, alt or shift")),
            }
        }
        let key = match key.trim() {
            "enter" => "return",
            "esc" => "escape",
            "del" => "delete",
            "plus" => "+",
            "minus" => "-",
            k => k,
        };
        let function =
            key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=20).contains(&n));
        if key.chars().count() != 1 && !function && !NAMED.contains(&key) {
            return Err(format!("\"{key}\" isn't a key"));
        }
        chord.key = key.to_owned();
        Ok(chord)
    }

    /// Whether a key that turns it into a command is held.
    pub fn commands(&self) -> bool {
        self.cmd || self.ctrl || self.alt
    }

    /// Whether it puts in text where the cursor is, or takes some out.
    pub fn puts(&self) -> bool {
        // AltGr is ctrl and alt.
        let types =
            !self.cmd && (!self.ctrl || self.alt) && (self.key.chars().count() == 1 || self.is("space"));
        types || matches!(&*self.key, "backspace" | "delete" | "v" | "x" | "y")
    }

    /// What it does where files are listed or in a field, if it is one of those that open nothing. Nothing of all others.
    pub fn stays(&self) -> Option<Stays> {
        let one = self.key.chars().next().filter(|_| self.key.chars().count() == 1);
        match &*self.key {
            _ if self.commands() => None,
            "tab" => Some(Stays::Moves),
            "space" if !self.shift => Some(Stays::Types),
            _ if one.is_some_and(char::is_alphanumeric) => Some(Stays::Types),
            _ if self.shift => None,
            "backspace" | "delete" => Some(Stays::Takes),
            "left" | "right" | "up" | "down" | "home" | "end" | "pageup" | "pagedown" | "escape" => {
                Some(Stays::Moves)
            }
            _ => None,
        }
    }

    /// Whether it is this key, whatever is held.
    pub fn is(&self, key: &str) -> bool {
        self.key == key
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in
            [(self.cmd, "cmd+"), (self.ctrl, "ctrl+"), (self.alt, "alt+"), (self.shift, "shift+")]
        {
            if held {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}
