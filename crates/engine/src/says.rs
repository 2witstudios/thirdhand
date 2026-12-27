//! What a window says around a button that only answers it. "OK" runs if every word there is known to ask
//! for nothing, and "Cancel" if it is known what it refuses.

use crate::deeds::{gives, loses};
use crate::draft::{NEAR, SMALL};
use crate::hands::{App, Kind};
use crate::known::{ASKS, ASKS_LAST, CONDITIONS, CONDITIONS_UNSPACED, PREVENTS, SAYS, SAYS_UNSPACED};
use crate::letters::{readable, spaced};
use crate::lexicon::WINDOWS;
use crate::list::List;
use crate::money::amounts;
use crate::names::{harmless, said, under_way};
use crate::phrases::{SAVING, SAVING_UNSPACED};
use crate::price::Prices;
use crate::risk::Risk;
use crate::set::sets;
use crate::view::{Control, Role, Tick, View};

/// With one of these, a sentence says what comes of a no.
static OTHERWISE: List = List::new(
    "\
    otherwise, unless, if you don't, if you do not, sonst, andernfalls, es sei denn, wenn sie nicht, sinon, à moins, \
    si vous ne, de lo contrario, a menos que, si no, caso contrário, a menos, altrimenti, a meno che, se non, anders, tenzij, \
    annars, ellers, medmindre, inaczej, chyba że, aksi halde, иначе, если вы не, وإلا, אחרת",
);
/// What isn't kept yet, where a window that closes asks about it.
static UNSAVED: List = List::new("unsaved, not saved");

/// The controls a step is judged with: those of its own window. A page can draw a window inside another
/// and say outside what it is about, so there it is everything.
pub(crate) fn scope<'v>(app: &App, view: &'v View, c: Option<&Control>) -> &'v [Control] {
    match c {
        Some(c) if app.kind != Kind::Browser && !c.in_page() => view.around(c.id),
        _ => &view.controls,
    }
}

/// What a question in a window is about: all that stands behind it, too. A dialog has it behind itself, and so has a
/// small window where nothing can be filled in, which some systems put a question in.
pub(crate) fn behind_too<'v>(view: &'v View, around: &'v [Control]) -> &'v [Control] {
    let asks = around.first().is_some_and(|w| match w.role {
        Role::Dialog => true,
        Role::Window => around.len() <= SMALL && !around.iter().any(|c| c.role.writes()),
        _ => false,
    });
    if asks { &view.controls } else { around }
}

/// Everything said there that could be about this control, in whatever role it is said. What is in a list was
/// written by anyone, and counts only if asked for.
pub(crate) fn said_around<'v>(app: &App, around: &'v [Control], c: &Control, rows: bool) -> Vec<&'v str> {
    let mut all: Vec<&str> = Vec::new();
    for t in around.iter().filter(|t| t.id != c.id && !t.secure && (rows || t.role != Role::Row)) {
        let tells = !t.role.acts() || matches!(t.role, Role::Row | Role::Image);
        // What stands on another control is its own affair, unless it is a sentence or it is ticked.
        let on = sets(t) && matches!(t.tick, Some(Tick::On | Tick::Mixed)) && !risks(&t.label).is_empty();
        if (tells || on || sentence(&t.label)) && t.label != app.name {
            all.push(&t.label);
        }
        if tells && t.value != t.label {
            all.push(&t.value);
        }
    }
    all.retain(|t| !t.trim().is_empty());
    all
}

/// The risks the words of a text in a window speak of. What a sum in it says is for [`crate::price`].
pub(crate) fn risks(text: &str) -> Vec<Risk> {
    let words = spaced(&readable(text));
    let mut risks = said(&WINDOWS, &words);
    if gives(&words) || ASKS.all().any(|asks| words[1..].strip_prefix(asks).is_some_and(gives)) {
        risks.push(Risk::Share);
    }
    if loses(&words) && !risks.contains(&Risk::Delete) {
        risks.push(Risk::Delete);
    }
    risks
}

/// What agreeing to all this comes to. Nothing if all of it is known to do no harm.
pub(crate) fn agreed(texts: &[&str], prices: &Prices<'_>) -> Vec<Risk> {
    // A window that says nothing hasn't said what it is about.
    if texts.is_empty() { vec![Risk::Unclear] } else { asked_of(texts, prices) }
}

/// The same for a button that says itself what it does, and may be the answer to more.
pub(crate) fn asked_of(texts: &[&str], prices: &Prices<'_>) -> Vec<Risk> {
    let unknown: Vec<&&str> = texts.iter().filter(|t| !statement(t)).collect();
    let mut all: Vec<Risk> = unknown.iter().flat_map(|t| risks(t)).collect();
    all.extend(unknown.iter().any(|t| prices.cost(t)).then_some(Risk::Pay));
    if all.is_empty() && !unknown.is_empty() {
        all.push(Risk::Unclear);
    }
    all
}

/// What is said beside "Save" that it doesn't do anyway. Where a closing window asks whether to save, that question is
/// answered by it, and what is lost without it is kept: "Your changes will be lost if you don't save them."
pub(crate) fn beside_saving(mut texts: Vec<&str>) -> Vec<&str> {
    // A document can have any name.
    let bare = |t: &str| t.split(['“', '”', '„', '"', '«', '»']).step_by(2).collect::<Vec<_>>().join(" ");
    let asks = |t: &str| {
        let words = spaced(&readable(&bare(t)));
        question(t) && (SAVING.has(&words) || SAVING_UNSPACED.holds(&words)) && risks(&bare(t)).is_empty()
    };
    let one = |t: &str| {
        let words = spaced(&readable(t));
        (loses(&words) || UNSAVED.has(&words)) && risks(t).iter().all(|r| *r == Risk::Delete)
    };
    // Each of its sentences, or one could hide behind another.
    let unsaved = |t: &str| !question(t) && bare(t).split(". ").all(one);
    if texts.iter().any(|t| asks(t)) {
        texts.retain(|t| !amounts(t).is_empty() || !asks(t) && !unsaved(t));
    }
    texts
}

/// What refusing all this comes to, by a button of this name: it is judged by what it ends. In a dialog that is
/// a form, it drops the form. Elsewhere it has to be known what is refused: an order, a backup, a booking.
pub(crate) fn refused(texts: &[&str], label: &str, form: bool) -> Vec<Risk> {
    let button = spaced(&readable(label));
    let sentences: Vec<&str> = texts.iter().copied().filter(|t| sentence(t) && !statement(t)).collect();
    let asked = sentences.iter().any(|t| safe_to_refuse(t));
    let mut all = Vec::new();
    let named = |t: &&str| !sentence(t) && spaced(&readable(t)).contains(&button);
    if texts.iter().any(|t| under_way(t)) {
        all.push(Risk::Unclear);
    }
    if !asked && (!form || texts.iter().any(named)) {
        all.push(Risk::Unclear);
    }
    for t in sentences {
        let words = spaced(&readable(t));
        // "Do you want to cancel your order?" "Cancel."
        let itself = words.contains(&button);
        let unsaved =
            question(t) && (SAVING.has(&words) || SAVING_UNSPACED.holds(&words)) && !t.contains('%');
        // "This can't be undone." under "Delete them?", or "It has no subject." under "Send it anyway?". One that says
        // when something happens can speak of the refusal.
        let depends = CONDITIONS.has(&words.replace(" this ", " ")) || CONDITIONS_UNSPACED.holds(&words);
        let part = asked && !question(t) && !OTHERWISE.has(&words) && (!risks(t).is_empty() || !depends);
        if unsaved {
            all.push(Risk::Delete);
        } else if itself || !safe_to_refuse(t) && !part {
            all.push(Risk::Unclear);
        }
    }
    all
}

/// Whether it is a question about one risky thing, asked straight: no to it does no harm. "Keep these?" and
/// "Stop deleting?" aren't, nor is "Block this payment?", where no lets it go on.
fn safe_to_refuse(text: &str) -> bool {
    let words = spaced(&readable(text));
    if !question(text) || PREVENTS.has(&words) {
        return false;
    }
    // What is asked about begins here.
    let after =
        |e: &str| words[1..].strip_prefix(e).filter(|rest| rest.starts_with(' ')).map(|_| e.len() + 2);
    let first = ASKS.all().filter_map(after).max();
    let last = ASKS_LAST.all().filter_map(after).max();
    let asks = first.max(last);
    // "Are you sure?" is about what else is said.
    if asks.is_some_and(|at| at >= words.len()) {
        return true;
    }
    let (from, end) = (asks.unwrap_or(1), words.trim_end().len());
    let [(_, one)] = WINDOWS.find(&words)[..] else { return false };
    one.from == from || last.is_some() && one.to == end
}

/// Whether it asks for a decision: "Do you want to go on?", and not "Need help?".
pub(crate) fn decides(text: &str) -> bool {
    let words = spaced(&readable(text));
    let begins = |e: &str| words[1..].strip_prefix(e).is_some_and(|rest| rest.starts_with(' '));
    question(text) && (!risks(text).is_empty() || ASKS.all().chain(ASKS_LAST.all()).any(begins))
}

/// Whether something beside a link or a tab makes it an answer: anything in its dialog that asks, warns or has a sum, or
/// a sentence near it on a page that asks for a decision, speaks of a risk or has a sum.
pub(crate) fn asked_beside(around: &[Control], c: &Control, view: &View) -> bool {
    let says = |o: &Control, asks: &dyn Fn(&str) -> bool| {
        o.id != c.id && !o.role.acts() && o.in_page() == c.in_page() && (asks(&o.label) || asks(&o.value))
    };
    let at = around.iter().position(|o| o.id == c.id).unwrap_or(0);
    let near = &around[at.saturating_sub(NEAR)..around.len().min(at + NEAR + 1)];
    let decision = |t: &str| question(t) && (decides(t) || !amounts(t).is_empty());
    let warns = |t: &str| question(t) || !risks(t).is_empty() || !amounts(t).is_empty();
    near.iter().any(|o| says(o, &decision))
        || view.dialog(c.id).is_some_and(|all| all.iter().any(|o| says(o, &warns)))
}

pub(crate) fn question(text: &str) -> bool {
    readable(text).contains(['?', '؟'])
}

/// Whether it says something, rather than being the name of something.
pub(crate) fn sentence(text: &str) -> bool {
    let clear = readable(text);
    let clear = clear.trim_end().trim_end_matches("...");
    clear.ends_with(['.', '?', '!', '。', '؟', '।'])
        || clear.split_whitespace().count() > 4
        || clear.chars().filter(|c| *c > '\u{2e80}').count() > 9
}

/// Whether all it says is known to ask for nothing and to do nothing.
pub(crate) fn statement(text: &str) -> bool {
    let clear = readable(text);
    let bare = clear.trim().trim_end_matches(['.', '!', '。', '…']);
    if !bare.contains(char::is_alphabetic) {
        // A clock, or a number. A picture can say anything.
        let plain = |c: char| c.is_numeric() || c.is_whitespace() || (c.is_ascii() && c != '?');
        return bare.chars().all(plain) && amounts(text).is_empty();
    }
    let plain = |c: char| {
        c.is_alphanumeric() || c == ' ' || c == '\'' || c == '-' || ('\u{900}'..='\u{e4e}').contains(&c)
    };
    // Nothing known is long, and a page can say a word a million times.
    if bare.len() > 200 || !bare.chars().all(plain) {
        return false;
    }
    if SAYS.is(&spaced(bare)) {
        return true;
    }
    if !risks(text).is_empty() {
        return false;
    }
    let numbers = |w: &str| if w.chars().all(char::is_numeric) { "#".to_owned() } else { w.to_owned() };
    let words = spaced(bare).split_whitespace().map(numbers).collect::<Vec<_>>().join(" ");
    let free = |rest: &str| {
        let rest = format!(" {} ", rest.trim());
        !CONDITIONS.has(&rest) && !CONDITIONS_UNSPACED.holds(&rest)
    };
    let few = |rest: &str, most: usize| rest.split_whitespace().count() <= most;
    let says = |e: &str| {
        let before = words.strip_suffix(e).filter(|r| r.is_empty() || r.ends_with(' '));
        let after = words.strip_prefix(e).filter(|r| r.is_empty() || r.starts_with(' '));
        words == e
            || !e.contains('#')
                && (before.is_some_and(|r| few(r, 4) && free(r))
                    || after.is_some_and(|r| few(r, 2) && free(r)))
    };
    let short = words.chars().count() <= 14 && free(&words);
    harmless(bare) || SAYS.all().any(says) || short && SAYS_UNSPACED.holds(&words)
}

#[cfg(test)]
#[path = "../tests/unit/says.rs"]
mod tests;
