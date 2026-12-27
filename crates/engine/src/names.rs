//! What one name means: whether it is known to do no harm, and what it is called if it isn't.

use crate::known::*;
use crate::letters::{disguised, ends_in, humps, readable, spaced, spelled, unmasked};
use crate::lexicon::{At, Hit, Lexicon, NAMES as RISKY, WINDOWS, entries, part};
use crate::phrases::*;
use crate::risk::Risk;

/// Every risk a name speaks of, the first one first. None says only that no risky word was found.
pub(crate) fn risks(label: &str) -> Vec<Risk> {
    let mut risks = worded(label);
    if !amounts(label).is_empty() && !risks.contains(&Risk::Pay) && risks != [Risk::Unclear] {
        risks.push(Risk::Pay);
    }
    risks
}

/// The same by its words alone: a price in it is no risk.
pub(crate) fn worded(label: &str) -> Vec<Risk> {
    let clear = readable(label);
    let words = spaced(&clear);
    if disguised(&words) {
        return vec![Risk::Unclear];
    }
    let mut risks = spoken(&clear, &words);
    if risks.is_empty() && !spoken(&unmasked(&clear), &spaced(&unmasked(&clear))).is_empty() {
        risks.push(Risk::Unclear);
    }
    risks
}

fn spoken(clear: &str, words: &str) -> Vec<Risk> {
    let loses = has(words, LOSES) || holds(words, LOSES_UNSPACED);
    if !loses && (is(words, HARMLESS) || is(words, NAMES))
        || !loses && shows(clear, words) && !RISKY.begins(words)
    {
        return Vec::new();
    }
    let mut risks = said(&RISKY, words);
    if risks.is_empty() {
        risks = said(&RISKY, &spaced(&humps(clear)));
    }
    if risks.is_empty() {
        risks.extend(spelled(words).and_then(|letters| RISKY.spelled(&letters)));
    }
    if loses && !risks.contains(&Risk::Delete) {
        risks.push(Risk::Delete);
    }
    risks
}

/// The risks in these words, without what only names a thing: "Send settings", "付款日期".
pub(crate) fn said(lexicon: &Lexicon, words: &str) -> Vec<Risk> {
    let thing = |rest: &str| entries(THINGS).chain(entries(THINGS_UNSPACED)).any(|t| t == rest.trim());
    let mut risks = Vec::new();
    for (risk, hit) in lexicon.find(words) {
        if (risk == Risk::Delete || !thing(&words[hit.to..])) && !risks.contains(&risk) {
            risks.push(risk);
        }
    }
    risks
}

/// Whether its only risky words are ones that mostly mean something milder: "Reset", "Merge". They still
/// name what is asked, but the person may say not to ask again.
pub(crate) fn doubtful(label: &str) -> bool {
    let words = spaced(&readable(label));
    let mild = |(_, hit): &(Risk, Hit)| entries(DOUBTFUL).any(|d| d == &words[hit.from..hit.to]);
    let found = RISKY.find(&words);
    amounts(label).is_empty() && !found.is_empty() && found.iter().all(mild)
}

/// Whether a button of this name is known to do no harm, wherever it stands.
pub(crate) fn harmless(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    let known = known(label);
    let secret = has(&words, PASSWORDS) || holds(&words, PASSWORDS_UNSPACED);
    // "Show profile publicly" does more than show.
    let open = |r: &Risk| matches!(r, Risk::Publish | Risk::Pay | Risk::Install);
    let shows =
        shows(&clear, &words) && said(&RISKY, &words).is_empty() && !said(&WINDOWS, &words).iter().any(open);
    !disguised(&words) && one(&clear) && amounts(label).is_empty() && !secret && (known || shows)
}

/// The same by its whole name only, whatever it begins with.
pub(crate) fn known(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    let whole = is(&words, NAMES) || is(&words, HARMLESS);
    one(&clear) && (whole || opens_more(&clear) && is(&format!("{}... ", words.trim_end()), NAMES))
}

/// Whether it saves what is open, and says nothing else.
pub(crate) fn saves(label: &str) -> bool {
    is(&spaced(&readable(label)), SAVES)
}

/// "Print…": it asks more before anything happens.
fn opens_more(clear: &str) -> bool {
    clear.trim_end().ends_with("...")
}

/// Whether it begins or ends with a word for showing something, and says only that.
fn shows(clear: &str, words: &str) -> bool {
    let bare = words.trim_start();
    let after = |e: &str| bare.strip_prefix(e).filter(|rest| rest.starts_with(' '));
    // What it begins with isn't joined to anything.
    let rest = entries(SHOWS).filter_map(after).min_by_key(|rest| rest.len());
    let begins = rest.is_some() || entries(SHOWS_UNSPACED).any(|e| bare.starts_with(e));
    let more = rest.unwrap_or(words);
    (begins || ends_in(words, SHOWS_LAST, SHOWS_LAST_UNSPACED))
        && one(clear)
        && !has(more, JOINS)
        && !holds(words, JOINS_UNSPACED)
}

/// Whether nothing stands in it but words, so that no second thing can hide behind a sign.
fn one(clear: &str) -> bool {
    let bare = clear.trim().trim_end_matches(['.', ':']);
    spaced(bare).trim().chars().count()
        == bare.split_whitespace().collect::<Vec<_>>().join(" ").chars().count()
        && !clear.trim().contains(['\n', '\r', '⏎'])
}

/// What a button does to the window it stands in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Answers {
    /// "OK": it agrees to whatever the window says, and ends it.
    Agrees,
    /// "Cancel".
    Refuses,
}

/// Whether a button only answers its window.
pub(crate) fn answers(label: &str) -> Option<Answers> {
    let clear = readable(label);
    let words = spaced(&clear);
    let mark = !clear.trim().is_empty() && clear.chars().all(|c| "✓✔☑✅👍 ".contains(c));
    if !one(&clear) && !mark {
        None
    } else if mark || is(&words, NOTED) {
        Some(Answers::Agrees)
    } else {
        is(&words, REFUSES).then_some(Answers::Refuses)
    }
}

/// Whether it agrees to something, though it calls itself a list or a tab.
pub(crate) fn agrees(label: &str) -> bool {
    is(&spaced(&readable(label)), AGREES)
}

/// Whether a field holds a password, though it may show it.
pub(crate) fn password(label: &str) -> bool {
    let words = spaced(&readable(label));
    has(&words, PASSWORDS) || holds(&words, PASSWORDS_UNSPACED)
}

/// Whether it types what is on the clipboard, or was kept, where the cursor is.
pub(crate) fn pastes(label: &str) -> bool {
    let words = spaced(&readable(label));
    has(&words, PASTES) || holds(&words, PASTES_UNSPACED)
}

/// Whether a field looks for something, going by how its name begins.
pub(crate) fn searches(field: &str) -> bool {
    let words = spaced(&readable(field));
    let begins = entries(SEARCHES).any(|e| part(&words, e, At::First))
        || entries(SEARCHES_UNSPACED).any(|e| words.trim().starts_with(e));
    // "Search or type a command" takes one.
    begins && !has(&words, JOINS) && said(&RISKY, &words).is_empty()
}

/// Whether a browser's field looks on the page only, and takes no address.
pub(crate) fn on_page(field: &str) -> bool {
    is(&spaced(&readable(field)), ON_PAGE)
}

/// Whether Return begins a new line in this large field of a page.
pub(crate) fn paper(field: &str) -> bool {
    is(&spaced(&readable(field)), PAPER)
}

/// Whether everything in a menu of this name only shows or orders something.
pub(crate) fn sorts(menu: &str) -> bool {
    is(&spaced(&readable(menu)), SORTS)
}

/// The same for a menu of the menu bar.
pub(crate) fn looking(menu: &str) -> bool {
    is(&spaced(&readable(menu)), LOOKING)
}

/// Whether a word in it looks like a file's name: "invoice.pdf.exe · 2 MB".
pub(crate) fn file(label: &str) -> bool {
    let words = readable(label);
    words.split(|c: char| !c.is_alphanumeric() && !"._-".contains(c)).any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let Some((name, kind)) = word.rsplit_once('.') else { return false };
        let letters = kind.starts_with(char::is_alphabetic) && kind.len() <= 14 || kind == "7z";
        let capital = |s: &str| s.starts_with(char::is_uppercase);
        let initials = name.chars().count() == 1 && (capital(name) && capital(kind) || kind.len() == 1);
        let address = kind == "com" && !name.contains('.');
        !name.is_empty()
            && letters
            && !initials
            && !address
            && !is(&format!(" {} ", word.to_lowercase()), NO_FILES)
    })
}

/// Every sum of money in it, as it is written there.
pub(crate) fn amounts(text: &str) -> Vec<String> {
    let clear = readable(text);
    let all: Vec<char> = clear.chars().collect();
    let sign = |c: char| "$€£¥₹₽₩₺₴₫฿₪".contains(c);
    let number = |c: char| c.is_numeric() || ".,' ".contains(c);
    let mut found = Vec::new();
    for (at, _) in all.iter().enumerate().filter(|(_, c)| sign(**c)) {
        let before = all[..at].iter().rev().take_while(|c| number(**c)).count();
        let after = all[at + 1..].iter().take_while(|c| number(**c)).count();
        // "5 €" and "$5", and in "from 3 to $5" the 5.
        let has = |s: &[char]| s.iter().any(|c| c.is_numeric());
        let sum: String = if has(&all[at + 1..=at + after]) {
            all[at..=at + after].iter().collect()
        } else if has(&all[at - before..at]) {
            all[at - before..=at].iter().collect()
        } else {
            continue;
        };
        let sum = sum.trim_matches([' ', '.', ',', '\'']).to_owned();
        if !found.contains(&sum) {
            found.push(sum);
        }
    }
    found
}

/// Whether the words are one of these, and nothing else.
fn is(words: &str, list: &'static str) -> bool {
    entries(list).any(|e| e == words.trim())
}

pub(crate) fn has(words: &str, list: &'static str) -> bool {
    entries(list).any(|e| part(words, e, At::Anywhere))
}

pub(crate) fn holds(words: &str, list: &'static str) -> bool {
    entries(list).any(|e| words.contains(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names() {
        for name in ["Undo", "Print…", "Show grid", "查看订单", "Nach oben anzeigen", "Find…", "OPEN…"]
        {
            assert!(harmless(name), "{name}");
        }
        for name in [
            "",
            "Open",
            "Print",
            "Show password",
            "Show ➜ Delete all",
            "Preview\nPublish now",
            "View * Pay now",
            "Copy = Send",
            "Preview and publish",
            "Browse",
            "Read for $5",
            "Undo, then send",
            "Merge",
            "Show profile publicly",
            "Unmute",
        ] {
            assert!(!harmless(name), "{name}");
        }
    }

    /// What is known to be harmless has no risky word in it, unless it is listed as a phrase.
    #[test]
    fn no_harmless_name_is_a_risky_word() {
        for name in entries(NAMES).chain(entries(SAVES)) {
            let words = spaced(name);
            assert!(is(&words, HARMLESS) || said(&RISKY, &words).is_empty(), "{name}");
        }
    }

    #[test]
    fn sums_of_money() {
        assert_eq!(amounts("Send a and transfer $9,000 to Bob for 5 €."), ["$9,000", "5 €"]);
        assert!(amounts("5 items, $ sign").is_empty());
    }
}
