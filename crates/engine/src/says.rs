//! What a window says around a button that only answers it. "OK" runs if every word there is known to ask
//! for nothing, and "Cancel" if it is known what it refuses.

use crate::deeds::{gives, loses};
use crate::draft::{NEAR, SMALL, carries};
use crate::hands::{Action, App, Kind};
use crate::known::{ASKS, ASKS_LAST, CONDITIONS, FILES, PREVENTS, SAYS};
use crate::letters::{readable, spaced, without_spaces};
use crate::lexicon::WINDOWS;
use crate::money::amounts;
use crate::names::{self, harmless, said, under_way};
use crate::phrases::SAVING;
use crate::price::Prices;
use crate::reach::{Cursor, cursor};
use crate::risk::Risk;
use crate::sentences::{as_it_is, goes_too};
use crate::set::{in_list, sets};
use crate::text::{clip, plainly};
use crate::view::{Control, Role, Tick, View};

/// The controls a step is judged with: those of its own window. A page can draw a window inside another
/// and say outside what it is about, so there it is everything.
pub(crate) fn scope<'v>(app: &App, view: &'v View, c: Option<&Control>) -> &'v [Control] {
    match c {
        Some(c) if app.kind != Kind::Browser && !c.in_page() => view.around(c.id),
        _ => &view.controls,
    }
}

/// The title of the window it is about. Nothing if it can be one of several that are called differently: a wrong name is
/// worse than none.
pub(crate) fn title(app: &App, action: &Action, view: &View) -> String {
    let on = action.control().map(|c| c.id).or_else(|| match cursor(view) {
        Cursor::In(c) => Some(c.id),
        _ => None,
    });
    let all = &view.controls;
    let at = on.and_then(|id| all.iter().position(|c| c.id == id));
    // What a page draws inside its window is called by the page.
    let drawn = |c: &Control| app.kind == Kind::Browser && c.in_page();
    let own = |c: &&Control| matches!(c.role, Role::Window | Role::Dialog) && !drawn(c);
    let name = |c: &Control| clip(&plainly(&c.label), 100);
    let around = at.into_iter().flat_map(|at| view.enclosing(at)).map(|of| &of[0]);
    let mut around = around.filter(own).map(name).filter(|name| !name.is_empty());
    if at.is_some_and(|at| drawn(&all[at])) {
        return around.last().unwrap_or_default();
    }
    // A menu can stand beside all windows, and says nothing of which one it is for.
    around.next().unwrap_or_else(|| {
        let mut names = all.iter().filter(|c| c.depth == 0).filter(own).map(name);
        let first = names.next().unwrap_or_default();
        if names.all(|name| name == first) { first } else { String::new() }
    })
}

/// Whether these are a window that may ask something about what is behind it: a dialog, or a small window, as some
/// systems put a question in one. It asks without a question mark too: "Type DELETE to confirm that this message goes."
pub(crate) fn asks(around: &[Control]) -> bool {
    around.first().is_some_and(|w| match w.role {
        Role::Dialog => true,
        Role::Window => around.len() <= SMALL,
        _ => false,
    })
}

/// What such a window is about: all that stands behind it, too.
pub(crate) fn behind_too<'v>(view: &'v View, around: &'v [Control]) -> &'v [Control] {
    if asks(around) { &view.controls } else { around }
}

/// Whether a question is all it says.
pub(crate) fn questions(c: &Control) -> bool {
    !c.role.acts() && question(c.words())
}

/// Whether the question itself says what it is about, with a file, an address or a name in quotes: "Delete “Lunch”?".
/// What is said beside it doesn't: "Delete this message? It moves to “Trash”."
pub(crate) fn names_it(c: &Control) -> bool {
    let clear = readable(c.words());
    let names = |before: &str| {
        let asked = before.rsplit(". ").next().unwrap_or(before);
        carries(asked) || asked.contains(QUOTES) || asked.contains(" '")
    };
    let mut parts = clear.split(['?', '؟']);
    // What comes after the last one is no question.
    parts.next_back();
    questions(c) && parts.any(names)
}

const QUOTES: [char; 8] = ['"', '“', '„', '‘', '«', '‹', '「', '『'];

/// Everything said there that could be about this control, in whatever role it is said. What is in a list was
/// written by anyone, and counts only if asked for, or if it is an option that is ticked.
pub(crate) fn said_around<'v>(app: &App, around: &'v [Control], c: &Control, rows: bool) -> Vec<&'v str> {
    let mut all: Vec<&str> = Vec::new();
    let ticked = |t: &Control| matches!(t.tick, Some(Tick::On | Tick::Mixed));
    let counts = |t: &Control| rows || !in_list(t) || t.role == Role::Option && ticked(t);
    for t in around.iter().filter(|t| t.id != c.id && !t.secure && counts(t)) {
        let tells = !t.role.acts() || matches!(t.role, Role::Row | Role::Image);
        // What stands on another control is its own affair, unless it is a sentence or it is ticked.
        let on = sets(t) && ticked(t) && !risks(&t.label).is_empty();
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
    if loses(text, &words) && !risks.contains(&Risk::Delete) {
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

/// What refusing all this comes to, by a button of this name: it is judged by what it ends. In a dialog that is
/// a form, it drops the form. Elsewhere it has to be known what is refused: an order, a backup, a booking.
pub(crate) fn refused(texts: &[&str], label: &str, form: bool) -> Vec<Risk> {
    let button = spaced(&readable(label));
    let mut asked_for = texts.iter().filter(|t| question(t)).map(|t| risks(t)).peekable();
    let deletes = asked_for.peek().is_some() && asked_for.all(|all| all == [Risk::Delete]);
    let known = |t: &str| statement(t) || as_it_is(t) || deletes && goes_too(t);
    let sentences: Vec<&str> = texts.iter().copied().filter(|t| sentence(t) && !known(t)).collect();
    // This one says itself what is refused.
    let asked = button == " skip this file " || sentences.iter().any(|t| safe_to_refuse(t));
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
        let unsaved = question(t) && SAVING.has(&words) && !t.contains('%');
        if unsaved {
            all.push(Risk::Delete);
        } else if itself || !safe_to_refuse(t) {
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
    // Without spaces, what looks like one word more can be a whole sentence.
    let listed = |w: &str| w == "#" || [&SAYS, &FILES].iter().any(|l| l.is(w)) || names::known(w);
    let free = |rest: &str| {
        let rest = format!(" {} ", rest.trim());
        !CONDITIONS.has(&rest) && rest.split_whitespace().all(|w| !without_spaces(w) || listed(w))
    };
    let few = |rest: &str, most: usize| rest.split_whitespace().count() <= most;
    let says = |e: &str| {
        let before = words.strip_suffix(e).filter(|r| r.is_empty() || r.ends_with(' '));
        let after = words.strip_prefix(e).filter(|r| r.is_empty() || r.starts_with(' '));
        words == e
            || !(e.contains('#') || without_spaces(e))
                && (before.is_some_and(|r| few(r, 4) && free(r))
                    || after.is_some_and(|r| few(r, 2) && free(r)))
    };
    let beside = |e: &str| words.contains(e) && words.split(e).flat_map(str::split_whitespace).all(listed);
    harmless(bare) || SAYS.all().any(|e| says(e) || without_spaces(e) && beside(e))
}

/// What a question adds where a rule asks about the front.
pub(crate) fn in_front(action: &Action) -> &'static str {
    match action {
        Action::Start(_) => ". It can come in front of you",
        Action::Front => "",
        _ => ". An app can come in front of you by it",
    }
}

#[cfg(test)]
#[path = "../tests/unit/says.rs"]
mod tests;
