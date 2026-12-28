//! What one name means: whether it is known to do no harm, and what it is called if it isn't.

use crate::again::once;
use crate::deeds::{gives, loses};
use crate::known::*;
use crate::letters::{disguised, humps, readable, spaced, spelled, unmasked};
use crate::lexicon::{Hit, Lexicon, NAMES as RISKY, WINDOWS};
use crate::list::distinct;
use crate::money::amounts;
use crate::phrases::*;
use crate::risk::Risk;
use crate::shown::shows;
use crate::view::Control;

/// Every risk a name speaks of, the first one first. None says only that no risky word was found.
pub(crate) fn risks(label: &str) -> Vec<Risk> {
    let mut risks = worded(label);
    let words = spaced(&readable(label));
    // "Reshare" shares as well.
    let again = once(&words).unwrap_or_default();
    for (risk, list) in [(Risk::Share, &SHARES), (Risk::Upload, &UPLOADS)] {
        if !risks.is_empty() && (list.has(&words) || list.has(&again)) {
            risks.push(risk);
        }
    }
    if !amounts(label).is_empty() && !risks.contains(&Risk::Pay) && risks != [Risk::Unread] {
        risks.push(Risk::Pay);
    }
    risks
}

/// The same by its words alone: a price in it is no risk.
pub(crate) fn worded(label: &str) -> Vec<Risk> {
    let clear = readable(label);
    let words = spaced(&clear);
    let mut risks = spoken(&clear, &words);
    let bare = unmasked(&clear);
    let hidden = if bare == clear { Vec::new() } else { spoken(&bare, &spaced(&bare)) };
    // Whoever hides what it is called may hide more than can be read.
    if disguised(&words) {
        risks.extend(hidden.into_iter().chain([Risk::Unread]));
        risks.sort_unstable();
        risks.dedup();
    } else if risks.is_empty() && !hidden.is_empty() {
        risks.push(Risk::Unread);
    }
    risks
}

fn spoken(clear: &str, words: &str) -> Vec<Risk> {
    let loses = loses(clear, words);
    if !loses && (HARMLESS.is(words) || NAMES.is(words) || STYLES.is(words))
        || !loses && one(clear) && shows(words) && !RISKY.begins(words)
    {
        return Vec::new();
    }
    let mut risks = said(&RISKY, words);
    let apart = humps(clear);
    if risks.is_empty() && apart != clear {
        risks = said(&RISKY, &spaced(&apart));
    }
    if risks.is_empty() {
        risks.extend(spelled(words).and_then(|letters| RISKY.spelled(&letters)));
    }
    if gives(words) && !risks.contains(&Risk::Share) {
        risks.push(Risk::Share);
    }
    if loses && !risks.contains(&Risk::Delete) {
        risks.push(Risk::Delete);
    }
    risks
}

/// The risks in these words, without what only names a thing: "Send settings", "付款日期".
pub(crate) fn said(lexicon: &Lexicon, words: &str) -> Vec<Risk> {
    let mut risks = Vec::new();
    for words in [Some(words.to_owned()), once(words), plain(words)].into_iter().flatten() {
        let hits = lexicon.find(&words).into_iter();
        risks.extend(
            hits.filter(|(r, hit)| *r == Risk::Delete || !THINGS.is(&words[hit.to..])).map(|(r, _)| r),
        );
    }
    distinct(risks)
}

/// The same words without "the", "your" and the like between them: whoever confirms "your order" confirms an order.
fn plain(words: &str) -> Option<String> {
    let all: Vec<&str> = words.split_whitespace().collect();
    let [first, between @ .., last] = &all[..] else { return None };
    let kept = between.iter().copied().filter(|w| !WHOSE.all().any(|whose| whose == *w));
    let kept: Vec<&str> = [*first].into_iter().chain(kept).chain([*last]).collect();
    (kept.len() < all.len()).then(|| format!(" {} ", kept.join(" ")))
}

/// Whether it is only the name of a thing where it is no button's: "Format", "Order".
pub(crate) fn thing(label: &str) -> bool {
    RISKY.alone(&spaced(&readable(label)))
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
    let secret = PASSWORDS.has(&words);
    // "Show profile publicly" does more than show.
    let open = |r: &Risk| matches!(r, Risk::Publish | Risk::Pay | Risk::Install);
    let shows = shows(&words) && said(&RISKY, &words).is_empty() && !said(&WINDOWS, &words).iter().any(open);
    !disguised(&words) && one(&clear) && amounts(label).is_empty() && !secret && (known || shows)
}

/// The same by its whole name only, whatever it begins with.
pub(crate) fn known(label: &str) -> bool {
    let clear = readable(label);
    let words = spaced(&clear);
    let whole = NAMES.is(&words) || STYLES.is(&words);
    one(&clear) && (whole || opens_more(&clear) && NAMES.is(&format!("{}... ", words.trim_end())))
}

/// Whether a link of this name only leads somewhere.
pub(crate) fn place(label: &str) -> bool {
    one(&readable(label)) && PLACES.names(label)
}

/// Whether a menu's item saves the open file.
pub(crate) fn saves_in(menu: &str, item: &str) -> bool {
    let clear = readable(item);
    let words = spaced(&clear);
    let dots = if opens_more(&clear) { "... " } else { "" };
    FILES.names(menu) && SAVES_IN_MENUS.is(&format!("{}{dots}", words.trim_end()))
}

/// Whether a menu's item takes back what was done last, whatever that was.
pub(crate) fn undoes(menu: &str, item: &str) -> bool {
    EDITS.names(menu) && one(&readable(item)) && undo(item) && !JOINS.has(&spaced(&readable(item)))
}

/// Whether it begins like "Undo Typing".
pub(crate) fn undo(item: &str) -> bool {
    let words = spaced(&readable(item));
    UNDOES.all().any(|e| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' ')))
}

/// Whether a list of this name only orders or shows, or sets how something looks.
pub(crate) fn views(list: &str) -> bool {
    SORTS.names(list) || VIEWS.names(list)
}

/// Whether it only keeps a draft.
pub(crate) fn drafts(label: &str) -> bool {
    matches!(spaced(&readable(label)).trim(), "save draft" | "save as draft")
}

/// "Print…": it asks more before anything happens.
fn opens_more(clear: &str) -> bool {
    clear.trim_end().ends_with("...")
}

/// Whether nothing stands in it but words, so that no second thing can hide behind a sign.
pub(crate) fn one(clear: &str) -> bool {
    let bare = clear.trim().trim_end_matches(['.', ':']);
    // "View/Sign": a sign with no space beside it is as long as the space it turns into.
    let word = |c: char| c.is_ascii_alphanumeric() || c.is_whitespace() || c == '-';
    if bare.contains(|c: char| !word(c) && spaced(&c.to_string()).trim().is_empty()) {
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
    AGREES.names(label)
}

/// The same for one in a dialog, or beside one that cancels.
pub(crate) fn commits(label: &str) -> bool {
    COMMITS.names(label) || APPLIES.names(label) || agrees(label)
}

/// Whether buttons are called that everywhere, so that it says nothing of what goes along.
pub(crate) fn everywhere(label: &str) -> bool {
    crate::own::everyday(label) || harmless(label) || answers(label).is_some()
}

/// Whether it confirms something, wherever the word stands in its name. In Korean that alone is every "OK".
pub(crate) fn confirms(label: &str) -> bool {
    let words = spaced(&readable(label));
    CONFIRMS.holds(&words) && words.trim() != "확인"
}

/// Whether it binds somebody, gives access or rings, which is no kind of sending or publishing.
pub(crate) fn binds(label: &str) -> bool {
    let words = spaced(&readable(label));
    BINDS.has(&words)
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
        let name = |c: &char| c.is_alphanumeric() || "._".contains(*c);
        let name: Vec<char> = text[..at].chars().rev().take_while(name).collect();
        name.into_iter().rev().collect::<String>().to_lowercase()
    });
    let known = |f: String| f.is_empty() || FORMULAS.all().any(|e| e == f);
    !text.contains(['|', '!', '[', '\'', '@']) && !text.contains("//") && calls.into_iter().all(known)
}

/// Whether a file of this name is plain text, which runs nothing when it is opened.
pub(crate) fn plain_text(label: &str) -> bool {
    ["txt", "md", "log"].iter().any(|kind| ends_in(label, kind))
}

/// Whether a file of this name is only read when it is opened.
pub(crate) fn document(label: &str) -> bool {
    DOCUMENTS.all().any(|kind| ends_in(label, kind))
}

fn ends_in(label: &str, kind: &str) -> bool {
    readable(label).trim().rsplit_once('.').is_some_and(|(_, last)| last.to_lowercase() == kind)
}

/// Whether a field holds a password, though it may show it.
pub(crate) fn password(label: &str) -> bool {
    let words = spaced(&readable(label));
    PASSWORDS.holds(&words) || PINS.is(&words)
}

impl Control {
    /// Whether it holds a password, though it may show it.
    pub fn is_password(&self) -> bool {
        self.secure || self.role.writes() && password(&self.label)
    }

    /// Whether it types what is on the clipboard, or was kept, where the cursor is.
    pub fn pastes(&self) -> bool {
        pastes(&self.label)
    }
}

/// Whether it types what is on the clipboard, or was kept, where the cursor is.
pub(crate) fn pastes(label: &str) -> bool {
    let words = spaced(&readable(label));
    PASTES.has(&words)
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

#[cfg(test)]
#[path = "../tests/unit/names.rs"]
mod tests;
