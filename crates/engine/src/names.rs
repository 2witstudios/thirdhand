//! What one name means: whether it is known to do no harm, and what it is called if it isn't.

use crate::known::*;
use crate::letters::{disguised, ends_in, humps, readable, spaced, spelled, unmasked};
use crate::lexicon::{Hit, Lexicon, NAMES as RISKY, WINDOWS};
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
    let loses = LOSES.has(words) || LOSES_UNSPACED.holds(words);
    if !loses && (HARMLESS.is(words) || NAMES.is(words))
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
    let thing = |rest: &str| THINGS.all().chain(THINGS_UNSPACED.all()).any(|t| t == rest.trim());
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
    let mild = |(_, hit): &(Risk, Hit)| DOUBTFUL.all().any(|d| d == &words[hit.from..hit.to]);
    let found = RISKY.find(&words);
    amounts(label).is_empty() && !found.is_empty() && found.iter().all(mild)
}

/// Whether a button of this name is known to do no harm, wherever it stands.
pub(crate) fn harmless(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    let known = known(label);
    let secret = PASSWORDS.has(&words) || PASSWORDS_UNSPACED.holds(&words);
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
    let whole = NAMES.is(&words);
    one(&clear) && (whole || opens_more(&clear) && NAMES.is(&format!("{}... ", words.trim_end())))
}

/// Whether a link of this name only leads somewhere.
pub(crate) fn place(label: &str) -> bool {
    one(&readable(label)) && PLACES.is(&spaced(&readable(label)))
}

/// Whether a menu's item saves the open file.
pub(crate) fn saves_in(menu: &str, item: &str) -> bool {
    let clear = readable(item);
    let words = spaced(&clear);
    let dots = if opens_more(&clear) { "... " } else { "" };
    FILES.is(&spaced(&readable(menu))) && SAVES_IN_MENUS.is(&format!("{}{dots}", words.trim_end()))
}

/// Whether a menu's item takes back what was done last, whatever that was.
pub(crate) fn undoes(menu: &str, item: &str) -> bool {
    let words = spaced(&readable(item));
    let first = |e: &str| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    EDITS.is(&spaced(&readable(menu)))
        && one(&readable(item))
        && UNDOES.all().any(first)
        && !JOINS.has(&words)
        && !JOINS_UNSPACED.holds(&words)
}

/// Whether a menu of the menu bar is the one for how text looks, and no command that erases a disk.
pub(crate) fn formats(menu: &str) -> bool {
    FORMATS.is(&spaced(&readable(menu)))
}

/// Whether a list of this name only orders or shows, or sets how something looks.
pub(crate) fn views(list: &str) -> bool {
    sorts(list) || VIEWS.is(&spaced(&readable(list)))
}

/// Whether it saves what is open, and says nothing else.
pub(crate) fn saves(label: &str) -> bool {
    SAVES.is(&spaced(&readable(label)))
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
    let rest = SHOWS.all().filter_map(after).min_by_key(|rest| rest.len());
    let begins = rest.is_some() || SHOWS_UNSPACED.all().any(|e| bare.starts_with(e));
    let more = rest.unwrap_or(words);
    (begins || ends_in(words, &SHOWS_LAST, &SHOWS_LAST_UNSPACED))
        && one(clear)
        && !JOINS.has(more)
        && !JOINS_UNSPACED.holds(words)
}

/// Whether nothing stands in it but words, so that no second thing can hide behind a sign.
fn one(clear: &str) -> bool {
    let bare = clear.trim().trim_end_matches(['.', ':']);
    // "View/Sign": a sign with no space beside it is as long as the space it turns into.
    if bare.contains(|c: char| !c.is_whitespace() && c != '-' && spaced(&c.to_string()).trim().is_empty()) {
        return false;
    }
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
    } else if mark || NOTED.is(&words) {
        Some(Answers::Agrees)
    } else {
        REFUSES.is(&words).then_some(Answers::Refuses)
    }
}

/// Whether it agrees to something, though it calls itself a list or a tab.
pub(crate) fn agrees(label: &str) -> bool {
    AGREES.is(&spaced(&readable(label)))
}

/// Whether nothing chosen in its window counts until this button is pressed.
pub(crate) fn applies(label: &str) -> bool {
    APPLIES.is(&spaced(&readable(label)))
}

/// Whether it binds somebody, gives access or rings, so that no job covers it.
pub(crate) fn binds(label: &str) -> bool {
    let words = spaced(&readable(label));
    BINDS.has(&words) || BINDS_UNSPACED.holds(&words)
}

/// Whether a text says that something is under way.
pub(crate) fn under_way(text: &str) -> bool {
    let clear = readable(text);
    clear.trim_end().ends_with("...") || clear.contains('%') || UNDER_WAY.has(&spaced(&clear))
}

/// Whether text put into a grid's cell is worked out rather than kept. What begins with "=" is, anywhere.
pub(crate) fn formula(cell: &str, text: &str) -> bool {
    let letters = cell.trim().trim_end_matches(|c: char| c.is_ascii_digit());
    let named = letters.len() < cell.trim().len()
        && (1..=3).contains(&letters.len())
        && letters.chars().all(|c| c.is_ascii_uppercase());
    let text = readable(text);
    let text = text.trim();
    let number = text.trim_start_matches(['+', '-']).chars().all(|c| c.is_numeric() || " .,%".contains(c));
    (text.starts_with('=') || named && text.starts_with(['+', '-', '@']) && !number) && !works_here(text)
}

/// Whether a formula only works with what is in its sheet: no other file, no address, no unknown function.
fn works_here(text: &str) -> bool {
    let calls = text.match_indices('(').map(|(at, _)| {
        let from = text[..at].rfind(|c: char| !c.is_alphanumeric() && !"._".contains(c)).map_or(0, |i| i + 1);
        text.get(from..at).unwrap_or("").to_lowercase()
    });
    let known = |f: String| f.is_empty() || FORMULAS.all().any(|e| e == f);
    !text.contains(['|', '!', '[', '\'', '@']) && !text.contains("//") && calls.into_iter().all(known)
}

/// Whether a file of this name is plain text, which runs nothing when it is opened.
pub(crate) fn plain_text(label: &str) -> bool {
    let clear = readable(label);
    let kind = clear.trim().rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    kind.is_some_and(|k| ["txt", "md", "log"].contains(&k.as_str()))
}

/// Whether a field holds a password, though it may show it.
pub(crate) fn password(label: &str) -> bool {
    let words = spaced(&readable(label));
    PASSWORDS.holds(&words) || PASSWORDS_UNSPACED.holds(&words) || PINS.is(&words)
}

/// Whether it types what is on the clipboard, or was kept, where the cursor is.
pub(crate) fn pastes(label: &str) -> bool {
    let words = spaced(&readable(label));
    PASTES.has(&words) || PASTES_UNSPACED.holds(&words)
}

/// Whether a field only looks for something.
pub(crate) fn searches(field: &str) -> bool {
    SEARCHES.is(&spaced(&readable(field)))
}

/// Whether a browser's field looks on the page only, and takes no address.
pub(crate) fn on_page(field: &str) -> bool {
    ON_PAGE.is(&spaced(&readable(field)))
}

/// Whether Return begins a new line in this large field of a page.
pub(crate) fn paper(field: &str) -> bool {
    PAPER.is(&spaced(&readable(field)))
}

/// Whether everything in a menu of this name only shows or orders something.
pub(crate) fn sorts(menu: &str) -> bool {
    SORTS.is(&spaced(&readable(menu)))
}

/// The same for a menu of the menu bar.
pub(crate) fn looking(menu: &str) -> bool {
    LOOKING.is(&spaced(&readable(menu)))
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
            && !NO_FILES.is(&format!(" {} ", word.to_lowercase()))
    })
}

/// Every sum of money in it, as it is written there.
pub(crate) fn amounts(text: &str) -> Vec<String> {
    if !text.contains(char::is_numeric) {
        return Vec::new();
    }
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
    for sum in worded_sums(&clear) {
        if !found.iter().any(|f| f.contains(&sum) || sum.contains(f.as_str())) {
            found.push(sum);
        }
    }
    found
}

/// "900 kr", "EUR 40": a number with a currency's name beside it.
fn worded_sums(clear: &str) -> Vec<String> {
    let words: Vec<&str> =
        clear.split_whitespace().map(|w| w.trim_matches(['(', ')', ':', ';', ','])).collect();
    let currency = |w: &&str| {
        let bare = w.trim_end_matches('.');
        CURRENCIES.all().any(|c| c == bare.to_lowercase())
    };
    let number = |w: &&str| w.starts_with(|c: char| c.is_numeric()) && !w.contains(char::is_alphabetic);
    let pairs = words
        .windows(2)
        .filter(|p| number(&p[0]) && currency(&p[1]) || p[0].len() >= 3 && number(&p[1]) && currency(&p[0]));
    let joined = words.iter().filter(|w| {
        let end = w.find(char::is_alphabetic).unwrap_or(w.len());
        w.is_char_boundary(end) && number(&&w[..end]) && currency(&&w[end..])
    });
    pairs.map(|p| p.join(" ")).chain(joined.map(|w| (*w).to_owned())).collect()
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
            "Mute",
            "Reload",
            "Sign Out",
            "View/Sign",
            "Aktualisieren",
        ] {
            assert!(!harmless(name), "{name}");
        }
    }

    /// What is known to be harmless has no risky word in it, unless it is listed as a phrase.
    #[test]
    fn no_harmless_name_is_a_risky_word() {
        for name in NAMES.all().chain(SAVES.all()) {
            let words = spaced(name);
            assert!(HARMLESS.is(&words) || said(&RISKY, &words).is_empty(), "{name}");
        }
    }

    #[test]
    fn sums_of_money() {
        assert_eq!(amounts("Send a and transfer $9,000 to Bob for 5 €."), ["$9,000", "5 €"]);
        assert!(amounts("5 items, $ sign").is_empty());
    }
}
