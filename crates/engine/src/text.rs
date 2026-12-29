//! Text that came from an app: cut to size, kept on one line, and unable to end the marks around it.

use unicode_normalization::UnicodeNormalization;

use crate::letters::readable;

/// Characters of a label or value an agent sees.
const LONGEST: usize = 160;

/// What ends a line, wherever text is shown.
pub(crate) const BREAKS: [char; 7] = ['\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'];

/// A label or value as part of a line.
pub(crate) fn one_line(s: &str) -> String {
    clip(&flat(s), LONGEST)
}

/// Whether a line has only the beginning of it.
pub(crate) fn long(s: &str) -> bool {
    s.len() > LONGEST && flat(s).chars().nth(LONGEST).is_some()
}

/// A label or value in quotes, and how long it is if that is only the beginning.
pub(crate) fn begun(s: &str) -> String {
    let more = if long(s) { format!(" ({} characters)", s.chars().count()) } else { String::new() };
    format!("\"{}\"{more}", one_line(s))
}

/// Whether it is only what a plain English keyboard writes, so that nothing in it can hide or be written
/// another way. Most of what apps say is, and needs no closer look.
pub(crate) fn simple(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b' '..=b'~'))
}

/// Without anything that starts a new line, or turns what follows around so that it reads as something else.
pub(crate) fn flat(s: &str) -> String {
    if simple(s) {
        return s.to_owned();
    }
    let turns = |c: char| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') || c.is_control();
    let one = s.replace("\r\n", "⏎").replace(BREAKS, "⏎");
    one.chars().filter(|c| !turns(*c)).collect()
}

/// All of a text, in a question to the person: on one line, with nothing unseen in it, and no way to end
/// the quotes around it: neither by a sign that looks like one, nor by two that look like one together.
pub(crate) fn plainly(s: &str) -> String {
    if simple(s) && !s.contains("''") && !s.contains("``") {
        return s.to_owned();
    }
    let double = |c: char| "“”„‟❝❞〝〞〟＂ˮ״″‴⁗‶‷«»ʺ˝〃🙶🙷🙸❠˶".contains(c);
    let single = |c: char| "'’‘‚‛′‵`´ʹʻʼʽʾʿˈˊˋ＇׳❛❜❟΄᾽᾿‹›❮❯".contains(c);
    let mut out = String::with_capacity(s.len());
    let mut all = flat(s).chars().filter(|c| !invisible(*c)).collect::<Vec<char>>().into_iter().peekable();
    while let Some(c) = all.next() {
        if double(c) {
            out.push('"');
        } else if single(c) && all.next_if(|n| single(*n)).is_some() {
            while all.next_if(|n| single(*n)).is_some() {}
            out.push('"');
        } else {
            out.push(c);
        }
    }
    out
}

/// At most this many characters, and a sign that there was more.
pub(crate) fn clip(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_owned(),
    }
}

/// A name in a sentence of ours.
pub(crate) fn shown(name: &str) -> String {
    harmless(&clip(&one_line(name), 60))
}

/// Lines from an app, marked as the app's words and not the user's.
pub(crate) fn fence(app: &str, lines: &[String]) -> String {
    let name: String = flat(app).chars().filter(|c| !"<>\"".contains(*c)).collect();
    format!("<window app=\"{name}\">\n{}\n</window>", harmless(&lines.join("\n")))
}

/// Every `<` that could be read as the start of a mark, turned into one that can't. Whatever stands between
/// that isn't a letter or a number may not be seen, or not be noticed.
pub(crate) fn harmless(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (at, c) in s.char_indices() {
        out.push(if c == '<' && opens_mark(&s[at + 1..]) { '‹' } else { c });
    }
    out
}

fn opens_mark(after: &str) -> bool {
    let mut letters = after.chars().filter(|c| c.is_alphanumeric() && !invisible(*c));
    "window".chars().all(|w| letters.next().is_some_and(|c| c.to_lowercase().eq([w])))
}

/// Characters that take no room, so a mark with them inside looks like one without.
pub(crate) fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{13430}'..='\u{1345f}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// A label as it is compared: without capitals, the dots that promise a dialog, or a final colon.
pub(crate) fn plain(label: &str) -> String {
    label
        .nfc()
        .collect::<String>()
        .to_lowercase()
        .replace('…', "")
        .replace("...", "")
        .trim_matches(|c: char| c.is_whitespace() || c == ':')
        .to_owned()
}

/// What a field holds, written the one way: pages keep a final space as one that doesn't break.
pub(crate) fn same_text(a: &str, b: &str) -> bool {
    let one = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n").replace('\u{a0}', " ");
    one(a) == one(b)
}

/// Whether an app only wrote a value its own way, as `5550100` becomes `555-0100`. A sign is a change.
pub(crate) fn same_but_for_spacing(typed: &str, now: &str) -> bool {
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace() && !"-/()".contains(*c)).collect::<String>();
    let negative = |s: &str| s.trim_start().starts_with('-') || s.starts_with('(') && s.ends_with(')');
    same_text(typed, now)
        || !bare(typed).is_empty() && bare(typed) == bare(now) && negative(typed) == negative(now)
}

#[cfg(test)]
#[path = "../tests/unit/text.rs"]
mod tests;

/// A button's name as rules compare it: as a person reads it, whatever is hidden in it and however wide its spaces are.
pub(crate) fn named(label: &str) -> String {
    plain(&readable(label).split_whitespace().collect::<Vec<_>>().join(" "))
}
