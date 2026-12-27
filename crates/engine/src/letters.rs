//! Labels made comparable: one way to write each letter, one space between words, nothing unseen.

use unicode_normalization::UnicodeNormalization;

use crate::list::List;
use crate::text::{invisible, simple};

/// The label with every letter written the one way, and without characters that take no room.
pub(crate) fn readable(label: &str) -> String {
    if simple(label) {
        return label.to_owned();
    }
    let plain = |c: char| match c {
        '’' => '\'',
        c if c.is_whitespace() => ' ',
        c => c,
    };
    label.nfkc().filter(|c| c.is_whitespace() || !invisible(*c)).map(plain).collect()
}

/// Its words in small letters, with exactly one space before, between and after them.
pub(crate) fn spaced(label: &str) -> String {
    if simple(label) {
        let mut words = String::with_capacity(label.len() + 2);
        words.push(' ');
        for word in label.split(|c: char| !c.is_ascii_alphanumeric() && c != '\'').filter(|w| !w.is_empty()) {
            words.extend(word.chars().map(|c| c.to_ascii_lowercase()));
            words.push(' ');
        }
        // No words are two spaces: one before, one after.
        if words.len() == 1 {
            words.push(' ');
        }
        return words;
    }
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

/// The alphabets apps are written in. A letter from anywhere else is there to pass for one of these.
#[derive(Clone, Copy, PartialEq)]
enum Alphabet {
    Latin,
    Greek,
    Cyrillic,
    Hebrew,
    Arabic,
    /// The scripts of India and South East Asia, which each word uses one of.
    South(u32),
    /// Chinese, Japanese and Korean, which stand beside Latin words without a space.
    East,
}

fn alphabet(c: char) -> Option<Alphabet> {
    use Alphabet::*;
    Some(match c {
        'a'..='z' | 'A'..='Z' | '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}' => Latin,
        '\u{370}'..='\u{3e1}' | '\u{1f00}'..='\u{1fff}' => Greek,
        '\u{400}'..='\u{52f}' => Cyrillic,
        '\u{590}'..='\u{5ff}' => Hebrew,
        '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' => Arabic,
        '\u{900}'..='\u{eff}' | '\u{1780}'..='\u{17ff}' => South(c as u32 / 0x80),
        '\u{1100}'..='\u{11ff}'
        | '\u{3040}'..='\u{30ff}'
        | '\u{3130}'..='\u{318f}'
        | '\u{31f0}'..='\u{31ff}' => East,
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{3005}' => East,
        '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}' => East,
        _ => return None,
    })
}

/// Letters of one alphabet that pass for another's can spell a word that isn't the one it looks like.
pub(crate) fn disguised(words: &str) -> bool {
    let word = |w: &str| {
        let mut first = None;
        w.chars().filter(|c| !c.is_numeric()).any(|c| match alphabet(c) {
            // Marks over and under a letter that no single letter has: struck through, or worse.
            None => c != 'µ' && c != '\'' && c != 'ª' && c != 'º',
            Some(Alphabet::East) => false,
            Some(a) => *first.get_or_insert(a) != a,
        })
    };
    // A whole word can be made of them: "сору" beside Latin ones, all of it Cyrillic.
    let alike =
        |w: &str| w.chars().count() > 1 && w.chars().all(|c| "аеорсухіјѕһԁвкмнтαορνικτυχ".contains(c));
    let latin = |w: &str| w.chars().any(|c| alphabet(c) == Some(Alphabet::Latin));
    words.split(' ').any(word) || words.split(' ').any(latin) && words.split_whitespace().any(alike)
}

/// The words with every sign that passes for a letter turned into that letter: "De1ete", "DeIete".
pub(crate) fn unmasked(clear: &str) -> String {
    let as_letter = |c: char| match c {
        '1' | 'I' | '|' => 'l',
        '0' => 'o',
        '3' => 'e',
        '5' | '$' => 's',
        '@' => 'a',
        c => c,
    };
    clear.chars().map(as_letter).collect()
}

/// Whether an entry stands at the end of these words.
pub(crate) fn ends_in(words: &str, spaced: &List, unspaced: &List) -> bool {
    let bare = words.trim_end();
    let whole = |e: &str| bare.strip_suffix(e).is_some_and(|rest| rest.is_empty() || rest.ends_with(' '));
    spaced.all().any(whole) || unspaced.all().any(|e| bare.ends_with(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The short way through for plain letters comes to the same as the long one.
    #[test]
    fn plain_letters_come_to_the_same() {
        for label in ["", " ", "Save As...", "don't  Save", "A/B-c_9", "50% off!", "...", "x"] {
            let long = spaced(&format!("{label}\u{3000}"));
            assert_eq!(spaced(label), long, "{label:?}");
            assert_eq!(readable(label), readable(&format!("{label}\u{200b}")));
        }
    }
}
