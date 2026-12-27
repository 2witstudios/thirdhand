//! How a question to the person is put together. A chat takes one line of 300 characters, so a long one comes in parts,
//! and a long list goes on in the next sentence. Nothing is left out, and nothing is too long to be asked.
//!
//! A name is always somebody's: what `fill` wrote yesterday comes back today as Apple's. So each stands in quotes, and
//! in them only signs that can't be taken for the end of the quotes, or for another sign.

use std::collections::BTreeSet;

use crate::secrets::Secrets;

/// The longest beginning of a question. It stands before every part.
const ABOUT: usize = 130;
/// The longest sentence. With the beginning and "(10 of 99)" it fits into a part.
const SENTENCE: usize = 155;
/// The longest piece of a name.
const PIECE: usize = 90;

/// Whether a sign may stand in quotes as it is: letters and digits of the languages that the store has, and plain
/// punctuation. Not every letter: some look like quotes, such as U+02BA, and some like nothing.
fn plain(c: char) -> bool {
    let letter = match c {
        ' '..='~' => return c.is_ascii_alphanumeric() || " .,:;-+&!?()/#%@_'".contains(c),
        '’' | '–' | '•' | '·' => return true,
        // The marks that Arabic, the scripts of India and Thai write with their letters.
        '\u{64c}'..='\u{652}' | '\u{e47}'..='\u{e4e}' => return true,
        '\u{900}'..='\u{dff}' if matches!(u32::from(c) & 0x7f, 0x3c | 0x4d) || c == '\u{dca}' => {
            return c != '\u{dbc}';
        }
        '×' | '÷' | 'ǀ'..='ǃ' => false,
        // Latin letters with an apostrophe in them.
        '\u{149}' | '\u{1e9a}' => false,
        // Letters of Chinese that are only strokes, and can pass for a quote.
        '丶' | '丷' | '冫' | '巜' | 'ㄍ' => false,
        // Latin, Greek and Cyrillic.
        'À'..='ɏ' | 'Ḁ'..='ỿ' | 'Ά'..='Ͽ' | 'Ѐ'..='ԯ' => true,
        // Hebrew and Arabic.
        'א'..='ת' | 'ؠ'..='ي' | '٠'..='٩' | 'ٱ'..='ۓ' | '۰'..='۹' => true,
        '\u{900}'..='\u{dff}' | 'ก'..='ๆ' | '๐'..='๙' => true,
        // Japanese, Chinese and Korean.
        '々' | '〇' | 'ぁ'..='ゖ' | 'ァ'..='ー' | '㐀'..='䶿' | '一'..='鿿' | '가'..='힣' | 'ㄅ'..='ㄯ' => {
            true
        }
        _ => false,
    };
    letter && c.is_alphanumeric()
}

/// The script of a letter. Digits and signs of ASCII are of none, and go with all.
fn script(c: char) -> Option<Script> {
    Some(match c {
        'a'..='z' | 'A'..='Z' | 'À'..='ɏ' | 'Ḁ'..='ỿ' => LATIN,
        'Ά'..='Ͽ' => 1,
        'Ѐ'..='ԯ' => 2,
        'א'..='ת' => 3,
        '\u{620}'..='\u{6ff}' => 4,
        '々'..='〇' | '㐀'..='鿿' => HAN,
        'ぁ'..='ー' => KANA,
        'ㄅ'..='ㄯ' => BOPOMOFO,
        '가'..='힣' => HANGUL,
        // India's scripts and Sinhala, of 128 signs each, and Thai.
        '\u{900}'..='\u{e4e}' => u32::from(c) >> 7,
        _ => return None,
    })
}

type Script = u32;
const LATIN: Script = 0;
const HAN: Script = 5;
const KANA: Script = 6;
const BOPOMOFO: Script = 7;
const HANGUL: Script = 8;

/// The scripts whose letters may stand together in this name: "Highly Restrictive" in Unicode's UTS #39, section 5.2.
/// So Latin letters go with Japanese, Chinese or Korean ones, and any other script stands alone. When a name isn't so,
/// the set that has the most of its letters stays.
fn together(name: &str) -> Vec<Script> {
    let scripts: Vec<Script> = name.chars().filter_map(script).collect();
    let mut sets = [KANA, BOPOMOFO, HANGUL].map(|own| vec![LATIN, HAN, own]).to_vec();
    sets.extend(scripts.iter().collect::<BTreeSet<_>>().into_iter().map(|s| vec![*s]));
    let has = |set: &Vec<Script>| scripts.iter().filter(|s| set.contains(s)).count();
    // Of two that have as many, the first.
    sets.into_iter().rev().max_by_key(has).unwrap_or_default()
}

/// Whether it is written above, below or behind a letter, and means nothing without one.
fn mark(c: char) -> bool {
    let n = u32::from(c);
    match n {
        0x64b..=0x65f | 0x670 | 0xe31 | 0xe34..=0xe3a | 0xe47..=0xe4e => true,
        // In every script of India the vowel signs stand after the letters, and so do the signs for the end of a word.
        0x900..=0xdff => {
            matches!(n & 0x7f, 0..=3 | 0x3c | 0x3e..=0x4f | 0x55..=0x57 | 0x62..=0x63 | 0x70..=0x71)
        }
        _ => false,
    }
}

/// Looks like one half of a quote: an apostrophe, the Hebrew yod, and the Arabic high hamza.
fn half(c: char) -> bool {
    matches!(c, '\'' | '’' | 'י' | '\u{674}')
}

/// Names that go into a question. A secret in one is hidden here, before anything is made of the name. The tool's own
/// words are never searched for one: a hole in "Give App Review the demo account" would say what the secret is.
pub(crate) struct Quotes(Secrets);

impl Quotes {
    pub(crate) fn of(secrets: &Secrets) -> Quotes {
        Quotes(secrets.clone())
    }

    /// A name in quotes, in pieces if it is very long.
    pub(crate) fn pieces(&self, name: &str) -> Vec<String> {
        pieces(&self.0.hide(name).replace("[hidden]", "(hidden)"))
    }

    /// The same as one text.
    pub(crate) fn shown(&self, name: &str) -> String {
        self.pieces(name).join(" ")
    }

    /// A sentence with a name in it, and the name after it when it is too long for one.
    pub(crate) fn named(&self, name: &str, called: &str, sentence: impl Fn(&str) -> String) -> Vec<Say> {
        let whole = sentence(&self.shown(name));
        if whole.chars().count() <= SENTENCE {
            return vec![line(whole)];
        }
        vec![line(sentence("whose name follows")), Say::List(called.to_owned(), self.pieces(name))]
    }

    /// The beginning of a question about an app, with its name and its bundle ID. When they are too long for that,
    /// they come first in what is said.
    pub(crate) fn about_app(
        &self,
        name: &str,
        id: &str,
        about: impl Fn(&str) -> String,
    ) -> (String, Vec<Say>) {
        let whole = about(&format!("{} ({})", self.shown(name), self.shown(id).trim_matches('"')));
        if whole.chars().count() <= ABOUT {
            return (whole, Vec::new());
        }
        let said = vec![
            Say::List("The app's name:".to_owned(), self.pieces(name)),
            Say::List("Its bundle ID:".to_owned(), self.pieces(id)),
        ];
        (about("the app that follows"), said)
    }
}

/// A name in quotes, in pieces if it is very long. What isn't plain is written out, and so is what could pass for
/// something else: a letter of another script than the rest, a mark without its letter, and the second of two signs
/// that each look like half a quote.
fn pieces(name: &str) -> Vec<String> {
    let together = together(name);
    let (mut all, mut last) = (vec![String::new()], None::<char>);
    for c in name.chars() {
        let theirs = script(c).is_some_and(|s| !together.contains(&s));
        let alone = mark(c) && last.and_then(script) != script(c);
        let twice = half(c) && last.is_some_and(half);
        let sign = if plain(c) && !theirs && !alone && !twice {
            c.to_string()
        } else {
            format!("<U+{:04X}>", u32::from(c))
        };
        last = Some(c);
        if all.last().is_some_and(|p| p.chars().count() + sign.len() > PIECE) {
            all.push(String::new());
        }
        if let Some(piece) = all.last_mut() {
            *piece += &sign;
        }
    }
    let end = all.len() - 1;
    let quoted = |(n, piece): (usize, &String)| {
        let (before, after) = (if n > 0 { "…" } else { "" }, if n < end { "…" } else { "" });
        format!("\"{before}{piece}{after}\"")
    };
    all.iter().enumerate().map(quoted).collect()
}

/// Something to say: a sentence, or the beginning of one that ends with a list.
#[derive(Clone, Debug)]
pub(crate) enum Say {
    /// Whole, and short enough to fit into any part.
    Line(String),
    /// Goes on in the next sentence, or in the next part, when it is long.
    List(String, Vec<String>),
}

pub(crate) fn line(text: impl Into<String>) -> Say {
    Say::Line(text.into())
}

/// A list, or nothing if it is empty.
pub(crate) fn list(what: impl Into<String>, all: Vec<String>) -> Option<Say> {
    (!all.is_empty()).then(|| Say::List(what.into(), all))
}

/// One question, or its parts: what it is about, then what there is to say. All parts are asked before anything is done.
pub(crate) fn question(about: &str, said: &[Say]) -> Vec<String> {
    let long = |text: &str| text.chars().count();
    let all: Vec<String> = said
        .iter()
        .map(|s| match s {
            Say::Line(text) => text.clone(),
            Say::List(what, all) => format!("{what} {}.", all.join(", ")),
        })
        .collect();
    let whole = format!("{about} {}", all.join(" "));
    if long(&whole) <= asking::LONGEST_QUESTION {
        return vec![whole.trim_end().to_owned()];
    }
    let room = asking::LONGEST_QUESTION.saturating_sub(long(about) + " (10 of 99) ".len());
    let mut parts = vec![String::new()];
    // Puts it at the end of the last part, or into a new one.
    let mut put = |between: &str, text: &str, after: usize, anew: &str| {
        if let Some(part) = parts.last_mut() {
            let between = if part.is_empty() { "" } else { between };
            if part.is_empty() || long(part) + between.len() + long(text) + after <= room {
                *part += &format!("{between}{text}");
                return;
            }
            if between == ", " {
                part.push('.');
            }
        }
        parts.push(format!("{anew}{text}"));
    };
    for one in said {
        match one {
            Say::Line(text) => put(" ", text, 0, ""),
            Say::List(what, all) => {
                for (n, item) in all.iter().enumerate() {
                    let end = if n + 1 == all.len() { "." } else { "" };
                    let (text, between) = if n == 0 {
                        (format!("{what} {item}{end}"), " ")
                    } else {
                        (format!("{item}{end}"), ", ")
                    };
                    put(between, &text, 1, &if n == 0 { String::new() } else { format!("{what} ") });
                }
            }
        }
    }
    numbered(about, &parts)
}

/// These parts and no others.
pub(crate) fn numbered(about: &str, parts: &[String]) -> Vec<String> {
    let all = parts.len();
    parts.iter().enumerate().map(|(n, part)| format!("{about} ({} of {all}) {part}", n + 1)).collect()
}

/// `matureOrSuggestiveThemes` as a person would write it.
pub(crate) fn words(name: &str) -> String {
    let apart =
        |c: char| if c.is_ascii_uppercase() { format!(" {}", c.to_ascii_lowercase()) } else { c.into() };
    name.chars().map(apart).collect::<String>().replace('_', " ").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(name: &str) -> String {
        Quotes(Secrets::default()).shown(name)
    }

    #[test]
    fn names_of_the_stores_languages_are_shown_as_they_are() {
        for name in [
            "Notes & Lists: 2 (Pro)",
            "Schöne Grüße",
            "L’été, déjà",
            "Σημειώσεις",
            "Заметки",
            "הערות",
            "ملاحظات",
            "नोट्स",
            "โน้ต",
            "メモ帳",
            "笔记",
            "메모",
            "Ghi chú",
            // Latin letters with Japanese, Chinese and Korean ones are ordinary there.
            "Notes メモ",
            "メモ帳 Pro",
            "Notes 笔记",
            "ㄅㄆ 筆記 Notes",
            "Notes 메모 筆記",
        ] {
            assert_eq!(shown(name), format!("\"{name}\""));
        }
    }

    #[test]
    fn what_looks_like_a_quote_or_like_nothing_is_written_out() {
        for sign in "\"“”„‟«»＂″ʺ〃❞❝״˝〞ˮ`´ᐦ\u{3164}\u{200b}\u{2800}\u{a0}\u{202e}\u{301}<>[]{}…\\\
                     「」『』〝〞〟＇丶丷冫巜ㄍ\u{149}\u{1e9a}\u{309b}\u{ff9e}\u{200e}\u{200f}\u{202a}\u{2066}\u{2069}\u{61c}\u{2060}\
                     \u{feff}\u{3000}\u{115f}\u{ffa0}\u{fe0f}\u{ad}".chars()
        {
            assert_eq!(shown(&format!("a{sign}b")), format!("\"a<U+{:04X}>b\"", u32::from(sign)));
        }
        assert_eq!(shown("a''b"), "\"a'<U+0027>b\"");
        assert_eq!(shown("a'b' c"), "\"a'b' c\"");
    }

    #[test]
    fn what_could_pass_for_something_else_is_written_out() {
        for (name, is) in [
            ("N\u{43e}tes", "N<U+043E>tes"),
            ("Замеtки", "Заме<U+0074>ки"),
            ("Nοtes", "N<U+03BF>tes"),
            ("Notes יומן", "Notes <U+05D9><U+05D5><U+05DE><U+05DF>"),
            // Latin letters can't go with Japanese and Korean ones at once.
            ("Notes メモ 메", "Notes メモ <U+BA54>"),
            ("Заметки メモ", "Заметки <U+30E1><U+30E2>"),
            ("יומן", "יומן"),
            ("הערות\u{5d9}\u{5d9}", "הערות\u{5d9}<U+05D9>"),
            ("Notes\u{64e}", "Notes<U+064E>"),
            ("شكرا\u{64b}", "شكرا<U+064B>"),
            ("โน้ต \u{e4a}", "โน้ต <U+0E4A>"),
            ("Notes 2", "Notes 2"),
        ] {
            assert_eq!(shown(name), format!("\"{is}\""));
        }
    }

    #[test]
    fn a_secret_is_hidden_in_a_name() {
        let mut secrets = Secrets::default();
        secrets.add("de\u{301}mo");
        assert_eq!(Quotes(secrets).shown("My de\u{301}mo app"), "\"My (hidden) app\"");
    }

    #[test]
    fn nothing_is_too_long_to_be_asked_and_nothing_is_left_out() {
        let odd = "″".repeat(300);
        let quotes = Quotes(Secrets::default());
        let (about, mut said) =
            quotes.about_app(&odd, &"x".repeat(155), |app| format!("Submit {app} to App Review?"));
        said.extend(quotes.named(&odd, "The group:", |n| format!("Give build 57 to TestFlight group {n}.")));
        let many: Vec<String> = (0..200).map(|n| format!("item{n}")).collect();
        said.extend(list("Of these:", many.clone()));
        let asked = question(&about, &said);
        assert!(
            asked.len() > 9 && asked.iter().all(|q| asking::Question::new(q, "x").is_some()),
            "{asked:?}"
        );
        let asked = asked.concat();
        assert_eq!(asked.matches("<U+2033>").count(), 600);
        assert!(many.iter().all(|m| asked.contains(m.as_str())));
    }

    #[test]
    fn words_of_a_name() {
        assert_eq!(words("matureOrSuggestiveThemes"), "mature or suggestive themes");
        assert_eq!(words("support_url"), "support url");
    }
}
