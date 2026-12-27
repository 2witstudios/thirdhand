//! What a name means, and what a window says around it.

use crate::letters::{disguised, ends_in, humps, readable, spaced, spelled};
use crate::lexicon::{At, Lexicon, NAMES, WARNINGS, WINDOWS, entries, part};
use crate::looks::*;
use crate::risk::Risk;

/// Every risk a name speaks of, the first one first.
pub(crate) fn name(label: &str) -> Vec<Risk> {
    let clear = readable(label);
    let words = spaced(&clear);
    if disguised(&words) {
        return vec![Risk::Unclear];
    }
    if has(&words, STILL) || holds(&words, STILL_UNSPACED) {
        return vec![Risk::Delete];
    }
    if harmless(&words) || looks(&clear, &words) && !NAMES.begins(&words) {
        return Vec::new();
    }
    let mut risks = said(&NAMES, &words);
    if risks.is_empty() {
        risks = said(&NAMES, &spaced(&humps(&clear)));
    }
    if risks.is_empty() {
        // "Allow and Run": each of them by itself.
        risks = apart(&words).flat_map(|one| said(&NAMES, &format!(" {one} "))).collect();
    }
    if risks.is_empty() {
        risks.extend(spelled(&words).and_then(|letters| NAMES.spelled(&letters)));
    }
    if costs(&clear) && !risks.contains(&Risk::Pay) {
        risks.push(Risk::Pay);
    }
    risks
}

/// The risks in these words, without what only names a thing: "Send settings", "付款日期".
fn said(lexicon: &Lexicon, words: &str) -> Vec<Risk> {
    let thing = |rest: &str| {
        let rest = rest.trim();
        entries(THINGS).chain(entries(THINGS_UNSPACED)).any(|t| t == rest)
    };
    let mut risks = Vec::new();
    for (risk, hit) in lexicon.find(words) {
        if (risk == Risk::Delete || !thing(&words[hit.to..])) && !risks.contains(&risk) {
            risks.push(risk);
        }
    }
    risks
}

/// The risks a window speaks of, around a button that only says yes to it. Anything it asks or says will
/// happen counts, in whatever language, unless that is over or about saving.
pub(crate) fn context(text: &str) -> Vec<Risk> {
    let clear = readable(text);
    let words = spaced(&clear);
    if over(&clear, &words) {
        return Vec::new();
    }
    if has(&words, STILL) || holds(&words, STILL_UNSPACED) {
        return vec![Risk::Delete];
    }
    let mut risks = said(&WINDOWS, &words);
    if costs(&clear) && !risks.contains(&Risk::Pay) {
        risks.push(Risk::Pay);
    }
    let states = clear.trim_end().ends_with(['.', '?', '!', '。', '؟', '।', '…', ';']);
    if risks.is_empty() && states && !about_saving(&clear, &words) {
        risks.push(Risk::Unclear);
    }
    risks
}

/// "Save changes?", and not "Save 30% with the yearly plan?"
fn about_saving(clear: &str, words: &str) -> bool {
    (has(words, SAVING) || holds(words, SAVING_UNSPACED)) && !clear.contains('%')
}

/// What saying no comes to: what isn't saved is lost.
pub(crate) fn declined(text: &str) -> Vec<Risk> {
    let clear = readable(text);
    let lost = asks(&clear) && about_saving(&clear, &spaced(&clear));
    if lost { vec![Risk::Delete] } else { Vec::new() }
}

fn asks(clear: &str) -> bool {
    clear.contains(['?', '؟'])
}

/// Whether it only tells of something over and done with.
fn over(clear: &str, words: &str) -> bool {
    let done = ends_in(words, ENDED, DONE_UNSPACED)
        || words.trim_start().starts_with('已')
        || has(words, DONE) && NAMES.find(words).is_empty();
    done && !asks(clear) && !has(words, WILL) && !holds(words, WILL_UNSPACED)
}

/// What a button that says nothing by itself agrees to, or one with a name nobody has listed.
pub(crate) fn agrees(label: &str) -> Agrees {
    let clear = readable(label);
    let words = spaced(&clear);
    let bare = words.trim();
    let first = |list: &'static str| entries(list).any(|e| part(&words, e, At::First));
    if entries(NOS).any(|n| n == bare) {
        return Agrees::Declines;
    }
    let mark = !clear.trim().is_empty() && clear.chars().all(|c| "✓✔☑✅👍 ".contains(c));
    if mark || entries(VAGUE).any(|v| v == bare) || first(GOES_ON) {
        return Agrees::ToWhatItSays;
    }
    if first(AGREES)
        || entries(AGREES_UNSPACED).any(|e| bare.starts_with(e))
        || ends_in(&words, AGREES_LAST, AGREES_LAST_UNSPACED)
    {
        return Agrees::ToSomething;
    }
    let plain = harmless(&words) || entries(PLAIN).any(|p| p == bare) || first(PLAIN_FIRST);
    if plain || looks(&clear, &words) { Agrees::ToNothing } else { Agrees::Perhaps }
}

pub(crate) enum Agrees {
    ToNothing,
    /// "No", which loses work when the question was about saving it.
    Declines,
    /// "OK": to whatever the window says.
    ToWhatItSays,
    /// "Confirm appointment".
    ToSomething,
    /// Nothing is known of its name.
    Perhaps,
}

/// Whether a window warns of something: in words that are seldom said otherwise, or by asking.
pub(crate) fn warns(text: &str) -> Vec<Risk> {
    let clear = readable(text);
    let words = spaced(&clear);
    if over(&clear, &words) {
        return Vec::new();
    }
    let risks = if asks(&clear) { said(&WINDOWS, &words) } else { said(&WARNINGS, &words) };
    if risks.is_empty() && has(&words, FUTURE) { vec![Risk::Unclear] } else { risks }
}

/// Whether a window says that a choice counts at once.
pub(crate) fn at_once(text: &str) -> Vec<Risk> {
    let words = spaced(&readable(text));
    let says = has(&words, AT_ONCE) || holds(&words, AT_ONCE_UNSPACED);
    if says { vec![Risk::Unclear] } else { Vec::new() }
}

/// Whether a price is in it: "€9.99".
fn costs(clear: &str) -> bool {
    let sign = |c: char| "$€£¥₹₽₩₺₴₫฿₪".contains(c);
    clear.contains(sign) && clear.contains(char::is_numeric)
}

/// Whether a field looks for something, going by how its name begins or ends.
pub(crate) fn searches(field: &str) -> bool {
    let words = spaced(&readable(field));
    let begins = entries(SEARCH).any(|e| part(&words, e, At::First))
        || entries(SEARCH_UNSPACED).any(|e| words.trim().starts_with(e));
    begins || ends_in(&words, SEARCH, SEARCH_UNSPACED)
}

/// Whether a browser's field looks on the page only, and takes no address.
pub(crate) fn on_page(field: &str) -> bool {
    let words = spaced(&readable(field));
    entries(ON_PAGE).any(|e| e == words.trim())
}

/// Whether all of it is one phrase that is known to do no harm, whatever its words mean apart.
fn harmless(words: &str) -> bool {
    entries(HARMLESS).any(|e| e == words.trim())
}

/// Whether it puts something where the cursor is.
pub(crate) fn pasting(label: &str) -> bool {
    let words = spaced(&readable(label));
    has(&words, PASTE) || holds(&words, PASTE_UNSPACED)
}

/// Whether everything in a menu of this name only shows something.
pub(crate) fn places(menu: &str) -> bool {
    let words = spaced(&readable(menu));
    entries(PLACES).any(|p| p == words.trim())
}

/// Whether a name only shows something or takes something back.
fn looks(clear: &str, words: &str) -> bool {
    let bare = words.trim_start();
    let after = |e: &str| bare.strip_prefix(e).filter(|rest| rest.starts_with(' '));
    // What it begins with isn't joined to anything: "How do I…", where "i" is an "and" elsewhere.
    let rest = entries(FIRST).filter_map(after).min_by_key(|rest| rest.len());
    let begins = rest.is_some() || entries(FIRST_UNSPACED).any(|e| bare.starts_with(e));
    (begins || ends_in(words, LAST, LAST_UNSPACED)) && !joined(clear, rest.unwrap_or(words))
}

/// Whether one thing to do is joined to another, by a word or by anything that stands between words.
fn joined(clear: &str, words: &str) -> bool {
    let inner = clear.trim().trim_end_matches(['.', '…', '?', '!', ':', '。', ')']);
    inner.contains([
        ',', ';', ':', '.', '!', '?', '&', '+', '/', '|', '(', '·', '•', '–', '—', '→', '>', '、', '。',
    ]) || inner.contains(" - ")
        || holds(words, JOINING_UNSPACED)
        || has(words, JOINING)
}

/// What a name joins, each by itself. Nothing for one that joins nothing.
fn apart(words: &str) -> impl Iterator<Item = String> {
    let mut parts = vec![String::new()];
    for word in words.split_whitespace() {
        match parts.last_mut() {
            Some(part) if !entries(JOINING).any(|j| j == word) => {
                part.push_str(if part.is_empty() { "" } else { " " });
                part.push_str(word);
            }
            _ => parts.push(String::new()),
        }
    }
    let several = parts.len() > 1;
    parts.into_iter().filter(move |p| several && !p.is_empty())
}

fn has(words: &str, list: &'static str) -> bool {
    entries(list).any(|e| part(words, e, At::Anywhere))
}

fn holds(words: &str, list: &'static str) -> bool {
    entries(list).any(|e| words.contains(e))
}
