//! Whether a key landed in the field it was judged for: that field then shows just what the key gives there. No text
//! leaves here, and no other text says that it landed elsewhere.

use crate::chord::Chord;

/// A field just before a key goes to it. Places are counted in characters.
#[derive(Clone)]
#[allow(missing_docs)]
pub struct Field {
    pub text: String,
    /// Where what is selected begins and ends. The same place twice is the cursor.
    pub from: usize,
    pub to: usize,
    /// How many places further on the cursor can be, where that isn't told.
    pub ends: usize,
}

impl Field {
    /// Each text it can hold after this key, and never the one it holds now. None if that can't be foretold.
    pub fn after(&self, key: &Chord) -> Vec<String> {
        let all: Vec<char> = self.text.chars().collect();
        let gives = |n| gives(&all, self.from + n, self.to + n, key);
        (0..=self.ends).filter_map(gives).filter(|new| *new != self.text).collect()
    }
}

fn gives(all: &[char], mut from: usize, mut to: usize, key: &Chord) -> Option<String> {
    let put = match (&*key.key, letter(key)) {
        _ if key.commands() => return None,
        ("space", _) => Some(' '),
        ("backspace" | "delete", _) if from != to => None,
        ("backspace", _) => (from = from.checked_sub(1)?, None).1,
        ("delete", _) => (to += 1, None).1,
        (_, Some(c)) if key.shift && c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase()),
        (_, Some(c)) if !key.shift => Some(c),
        _ => return None,
    };
    Some(all.get(..from)?.iter().copied().chain(put).chain(all.get(to..)?.iter().copied()).collect())
}

fn letter(key: &Chord) -> Option<char> {
    key.key.chars().next().filter(|_| key.key.chars().count() == 1)
}

/// The keys that went into one page and haven't been seen to land. A page that is held up can take them much later, in
/// whatever has the cursor then, so nothing but their own sign ends it.
#[derive(Default)]
pub struct Unseen(Vec<Chord>);

impl Unseen {
    /// A key goes into the page, whatever it was judged for.
    pub fn goes(&mut self, key: &Chord) {
        self.0.push(key.clone());
    }

    /// Whether a field that shows what this key gives shows this key, and not another one that is still on its way. If it
    /// replaced more than one character, one taken out can give the same: "aab" becomes "ab" either way.
    pub fn landed(&mut self, key: &Chord, replaced: usize) -> bool {
        let same = |other: &&Chord| alike(other, key) || replaced > 1 && takes(other);
        let only = self.0.iter().filter(same).count() == 1;
        self.0.retain(|other| !only || other != key);
        only
    }
}

fn takes(key: &Chord) -> bool {
    matches!(&*key.key, "backspace" | "delete") && !key.commands()
}

/// Whether another key can do to a text what this one does. Capitals can be locked, on some keyboards for more
/// than letters, and what a key gives then or with AltGr is the keyboard's to say, but for the letters of English.
fn alike(other: &Chord, key: &Chord) -> bool {
    let plain = |k: &Chord| letter(k).is_none_or(|c| c.is_ascii_alphabetic());
    let third = other.ctrl && other.alt;
    let unsure = letter(other).is_some() && (third || !plain(other));
    (third || !other.commands())
        && (other.key == key.key || takes(other) && takes(key) || unsure && !plain(key))
}
