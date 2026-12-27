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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords() {
        let read = |s: &str| Chord::parse(s).map(|c| c.to_string());
        for (written, meant) in [
            ("Cmd+Shift+S", "cmd+shift+s"),
            ("enter", "return"),
            ("option+F5", "alt+f5"),
            ("cmd++", "cmd++"),
            ("+", "+"),
        ] {
            assert_eq!(read(written).as_deref(), Ok(meant));
        }
        for bad in ["", "hyper+s", "cmd+save", "f40"] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
