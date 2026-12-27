//! Labels made comparable: one way to write each letter, one space between words, nothing unseen.

use unicode_normalization::UnicodeNormalization;

use crate::lexicon::entries;
use crate::text::invisible;

/// The label with every letter written the one way, and without characters that take no room.
pub(crate) fn readable(label: &str) -> String {
    let plain = |c: char| match c {
        '’' => '\'',
        c if c.is_whitespace() => ' ',
        c => c,
    };
    label.nfkc().filter(|c| c.is_whitespace() || !invisible(*c)).map(plain).collect()
}

/// Its words in small letters, with exactly one space before, between and after them.
pub(crate) fn spaced(label: &str) -> String {
    let mut known = String::with_capacity(label.len());
    for c in label.chars() {
        match PICTURES.iter().find(|p| p.0 == c) {
            Some((_, word)) => known.extend([" ", word, " "]),
            None => known.extend(c.to_lowercase()),
        }
    }
    let part = |c: char| c.is_alphanumeric() || c == '\'' || ('\u{300}'..='\u{36f}').contains(&c) || joins(c);
    let words: Vec<&str> = known.split(|c| !part(c)).filter(|w| !w.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// Vowel signs of Indic scripts and Thai, which Rust doesn't count as letters.
fn joins(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{903}' | '\u{93a}'..='\u{94f}' | '\u{e31}'..='\u{e4e}')
}

const PICTURES: [(char, &str); 9] = [
    ('🗑', "delete"),
    ('📤', "send"),
    ('📨', "send"),
    ('✉', "send"),
    ('📎', "attach"),
    ('🛒', "buy"),
    ('💳', "pay"),
    ('💸', "pay"),
    ('🚀', "publish"),
];

/// "deleteAccount" as "delete Account".
pub(crate) fn humps(label: &str) -> String {
    let mut out = String::new();
    let mut small = false;
    for c in label.chars() {
        if small && c.is_uppercase() {
            out.push(' ');
        }
        small = c.is_lowercase();
        out.push(c);
    }
    out
}

/// "D E L E T E  A L L" as "deleteall", if it is written like that.
pub(crate) fn spelled(words: &str) -> Option<String> {
    let mut run = String::new();
    let mut longest = String::new();
    for word in words.split_whitespace() {
        if word.chars().count() == 1 && word.chars().all(char::is_alphabetic) {
            run.push_str(word);
        } else {
            run.clear();
        }
        if run.len() > longest.len() {
            longest.clone_from(&run);
        }
    }
    (longest.chars().count() > 2).then_some(longest)
}

/// Letters of one alphabet that pass for another's can spell a word that isn't the one it looks like.
pub(crate) fn disguised(words: &str) -> bool {
    let latin = |c: char| c.is_ascii_alphabetic() || ('\u{c0}'..='\u{24f}').contains(&c);
    let other = |c: char| ('\u{370}'..='\u{52f}').contains(&c) && c != 'µ';
    // Phonetic and other letters that no app writes its buttons in.
    let odd = |c: char| matches!(c, '\u{250}'..='\u{2af}' | '\u{1d00}'..='\u{1d7f}' | '\u{a720}'..='\u{a7ff}' | '\u{13a0}'..='\u{13ff}');
    let alike =
        |w: &str| w.chars().all(|c| "аеорсухіјѕһԁвкмнтαορνικτυχ".contains(c)) && w.chars().count() > 1;
    let mixed = |w: &str| w.contains(latin) && w.contains(other);
    let beside = words.split(' ').any(|w| w.contains(latin)) && words.split_whitespace().any(alike);
    words.contains(odd) || words.split(' ').any(mixed) || beside
}

/// Whether an entry stands at the end of these words.
pub(crate) fn ends_in(words: &str, spaced: &'static str, unspaced: &'static str) -> bool {
    let bare = words.trim_end();
    let whole = |e: &str| bare.strip_suffix(e).is_some_and(|rest| rest.is_empty() || rest.ends_with(' '));
    entries(spaced).any(whole) || entries(unspaced).any(|e| bare.ends_with(e))
}
