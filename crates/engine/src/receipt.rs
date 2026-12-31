//! How a step ended, and what counts as having seen it.
//!
//! [`Evidence`] has no way to be made but [`Evidence::find`] and its two neighbours. They take what
//! only `watch` can make: a [`Seen`], which was read from the app, or what is told of one, and an [`Acted`], which a permit was
//! spent on. So nothing but an observation makes a `Confirmed`.

use crate::hands::{Action, Answer, App, Moment, Person, Ticket, Trouble, What};
use crate::record::Window;
use crate::set::in_list;
use crate::text::same_text;
use crate::told::Told;
use crate::view::{Control, Role, Tick, View};
use crate::watch::{Acted, GONE, HANGS, Heard, Seen};

/// The four ways a step ends.
#[derive(Clone, PartialEq, Debug)]
pub enum Receipt {
    /// The app was seen to be as asked, after the step.
    Confirmed(Evidence),
    /// Done, and nothing showed whether the app took it.
    Sent(Reason),
    /// Not done: the person or the rules said no.
    Refused(Reason),
    /// Not done, or done and seen to have come out otherwise. The reason says which.
    Failed(Reason),
}

/// What was seen. Only the code that observed the app can make one.
#[derive(Clone, PartialEq, Debug)]
pub struct Evidence {
    words: &'static str,
    at: Moment,
    proves: Option<Ticket>,
    /// Whether it shows what was asked. That something changed, or that this option is chosen, can come from a key as well.
    sure: bool,
}

/// Why a step isn't confirmed.
#[derive(Clone, PartialEq, Debug)]
pub struct Reason {
    /// Our own words.
    pub words: String,
    /// The app's words, which are shown apart from ours.
    pub seen: Vec<String>,
    /// Whether the steps after it are left out.
    pub stops: bool,
    /// Whether it was done all the same: always for a `Sent`, and for a `Failed` that was seen to have
    /// come out otherwise. Such a step isn't simply done again.
    pub done: bool,
}

impl Reason {
    /// In our words only. The list goes on after a `Sent` and stops after the others.
    pub(crate) fn new(words: impl Into<String>) -> Reason {
        Reason { words: words.into(), seen: Vec::new(), stops: false, done: false }
    }

    pub(crate) fn seeing(mut self, seen: Vec<String>) -> Reason {
        self.seen = seen;
        self
    }

    /// It was done, whatever came of it.
    pub(crate) fn done(mut self) -> Reason {
        self.done = true;
        self
    }

    pub(crate) fn stopping(mut self) -> Reason {
        self.stops = true;
        self
    }
}

/// A step that ends here, as failed.
pub(crate) fn failed(words: impl Into<String>) -> Receipt {
    Receipt::Failed(Reason::new(words))
}

impl Receipt {
    /// With a reason more, if there is one.
    pub(crate) fn because(mut self, why: Option<String>) -> Receipt {
        use Receipt::{Failed, Refused, Sent};
        if let (Failed(reason) | Sent(reason) | Refused(reason), Some(why)) = (&mut self, why) {
            reason.words += &format!(" {why}");
        }
        self
    }

    /// Whether the steps after it are left out.
    pub fn stops(&self) -> bool {
        match self {
            Receipt::Confirmed(_) => false,
            Receipt::Sent(r) => r.stops,
            Receipt::Refused(_) | Receipt::Failed(_) => true,
        }
    }

    /// A key of the person's came, and what was seen can be its doing.
    pub(crate) fn doubt(&mut self) {
        if matches!(self, Receipt::Confirmed(e) if !e.sure) {
            *self = Receipt::Sent(Reason::new("What is seen can come from the person's key.").done());
        }
    }

    /// What an agent reads. `sent` can't be taken for done.
    pub(crate) fn line(&self, step: &str) -> String {
        match self {
            Receipt::Confirmed(e) => format!("confirmed: {step}. {}", e.words),
            Receipt::Sent(r) => {
                format!("SENT, NOT CONFIRMED: {step}. {} Check before you call it done.", r.words)
            }
            Receipt::Refused(r) => format!("REFUSED: {step}. {}", r.words),
            Receipt::Failed(r) if r.done => {
                format!("FAILED: {step}. It was done, and didn't come out as asked. {}", r.words)
            }
            Receipt::Failed(r) => format!("FAILED: {step}. {}", r.words),
        }
    }

    /// The app's words that belong to it.
    pub(crate) fn seen(&self) -> &[String] {
        match self {
            Receipt::Confirmed(_) => &[],
            Receipt::Sent(r) | Receipt::Refused(r) | Receipt::Failed(r) => &r.seen,
        }
    }
}

/// What an action should lead to, which decides what can confirm it.
enum Aim<'a> {
    Text(&'a Control, &'a str),
    Number(&'a Control, f64),
    Tick(&'a Control, Tick),
    Selected(&'a Control),
    Cursor(&'a Control),
    Options(&'a Control),
    Option(&'a Control, &'a Control),
    /// Nothing to look at: only the app can say that it took it.
    Word,
}

fn aim(action: &Action) -> Aim<'_> {
    match action {
        Action::Write(c, text) => Aim::Text(c, text),
        Action::Set(c, n) => Aim::Number(c, *n),
        Action::Focus(c) => Aim::Cursor(c),
        Action::Unfold(c) => Aim::Options(c),
        // A button that opens a list of commands shows none of them afterwards.
        Action::Pick { of, option } if of.role != Role::MenuButton => Aim::Option(of, option),
        Action::Press(c) => match (c.role, c.tick) {
            (Role::Checkbox | Role::Switch | Role::Radio, Some(was)) => Aim::Tick(c, was),
            (Role::Radio | Role::Tab, _) => Aim::Selected(c),
            _ if in_list(c) => Aim::Selected(c),
            _ => Aim::Word,
        },
        _ => Aim::Word,
    }
}

/// What the window says about an aim.
#[derive(PartialEq)]
enum Look {
    AsAsked(&'static str),
    Otherwise(&'static str),
    Unclear,
}

fn look(aim: &Aim<'_>, view: &View) -> Look {
    let now = |c: &Control| view.get(c.id).filter(|n| n.role == c.role);
    match aim {
        Aim::Text(c, text) => match now(c) {
            Some(n) if same_text(&n.value, text) => Look::AsAsked("It holds that text."),
            Some(_) => Look::Otherwise("The field holds something else."),
            None => Look::Unclear,
        },
        Aim::Number(c, want) => match now(c).and_then(|n| number(&n.value)) {
            Some(n) if (n - want).abs() < 1e-6 => Look::AsAsked("It is at that number."),
            Some(_) => Look::Otherwise("It is at another number."),
            None => Look::Unclear,
        },
        Aim::Tick(c, was) => match now(c).and_then(|n| n.tick) {
            Some(Tick::On) if c.role == Role::Radio || *was == Tick::Off => Look::AsAsked("It is on."),
            Some(Tick::Off) if c.role != Role::Radio && *was == Tick::On => Look::AsAsked("It is off."),
            Some(t) if ![t, *was].contains(&Tick::Mixed) => Look::Otherwise("It didn't change."),
            // It can be a third mark, or one that couldn't be read.
            _ => Look::Unclear,
        },
        Aim::Selected(c) if now(c).is_some_and(|n| n.selected) => Look::AsAsked("It is selected."),
        Aim::Cursor(c) if view.focus == Some(c.id) => Look::AsAsked("It has the cursor."),
        Aim::Options(c) if view.options(c.id).next().is_some() => Look::AsAsked("Its options are showing."),
        Aim::Option(of, option) => match now(of) {
            // A list that is still closing swallows the next choice.
            Some(_) if view.options(of.id).next().is_some() => Look::Unclear,
            Some(n) if n.value == option.label => Look::AsAsked("It shows that option."),
            Some(_) => Look::Otherwise("It shows another option."),
            None => Look::Unclear,
        },
        Aim::Selected(_) | Aim::Cursor(_) | Aim::Options(_) | Aim::Word => Look::Unclear,
    }
}

pub(crate) fn number(text: &str) -> Option<f64> {
    text.trim().trim_end_matches('%').trim_end().parse().ok()
}

impl Evidence {
    /// What the app shows or said since an action that proves it, if anything does. `changed`: whether what the agent
    /// may see of the window is any different.
    pub(crate) fn find(acted: &Acted, seen: &Seen, heard: &Heard, changed: bool) -> Option<Evidence> {
        if seen.at < acted.done {
            return None;
        }
        let took = acted.answer == Answer::Handled || heard.said(What::Handled(acted.ticket));
        let aim = aim(&acted.action);
        // It may show this only because something earlier was put there behind its app's back.
        let old_news =
            already(acted) || acted.doubted && matches!(look(&aim, &acted.before), Look::AsAsked(_));
        let reached = took || matches!(acted.answer, Answer::Told | Answer::Promised) && !old_news;
        let proves = |words, sure| Some(Evidence { words, at: seen.at, proves: Some(acted.ticket), sure });
        if heard.said(What::Landed(acted.ticket)) {
            // A key of the person's can have given the same.
            return proves("The field it was meant for changed just as this key changes it.", false);
        }
        if reached && let Look::AsAsked(words) = look(&aim, seen) {
            return proves(words, !matches!(acted.action, Action::Pick { .. }));
        }
        // What has a state to show is judged by that alone. That a window for files is gone isn't seen of the page.
        let changed = shows_elsewhere(acted) && took && changed && taken(acted, seen).is_none();
        changed.then(|| proves("The app took it, and the window changed.", false)).flatten()
    }

    /// The text a `wait` is for, in a window read since the wait began.
    pub(crate) fn text(seen: &Told, began: Moment, text: &str, already: bool) -> Option<Evidence> {
        let words =
            if already { "It is there, and already was before the last action." } else { "It appeared." };
        let (at, proves, sure) = (seen.at, None, true);
        (at >= began && seen.shows(text)).then_some(Evidence { words, at, proves, sure })
    }

    /// The app in front, as the system says while it is there.
    pub(crate) fn front(person: &Person, app: &App, at: Moment) -> Option<Evidence> {
        let words = "It came forward, and the steps up to the next wait may too.";
        let there = person.front.app == Some(app.run) && person.front.window != Window::Asked;
        there.then_some(Evidence { words, at, proves: None, sure: true })
    }

    /// When it was seen.
    pub fn at(&self) -> Moment {
        self.at
    }

    /// The action it proves. A `wait` proves none.
    pub fn proves(&self) -> Option<Ticket> {
        self.proves
    }
}

/// Whether what was clicked to be chosen already was. That it still is says nothing of a click that the app may never have heard.
fn already(acted: &Acted) -> bool {
    let aim = aim(&acted.action);
    matches!(aim, Aim::Selected(_) | Aim::Tick(..)) && matches!(look(&aim, &acted.before), Look::AsAsked(_))
}

/// Whether only the app's word can prove it.
pub(crate) fn by_word(acted: &Acted) -> bool {
    matches!(aim(&acted.action), Aim::Word)
}

/// Whether what it brings is to be seen in other things: a row that is chosen can open something beside it.
pub(crate) fn shows_elsewhere(acted: &Acted) -> bool {
    matches!(aim(&acted.action), Aim::Word | Aim::Selected(_))
}

/// Whether what changed since can be what a step brought. That something else is chosen isn't, by itself. A number that is another one can be a clock or a counter, which
/// goes on by itself, and a page that only now can be read was there before.
pub(crate) fn can_answer(before: &View, now: &View) -> bool {
    let page = |v: &View| v.controls.iter().any(Control::in_page);
    let no_digits = |s: &str| s.chars().filter(|c| !c.is_numeric()).collect::<String>();
    let like = |a: &str, b: &str| a == b || no_digits(a) == no_digits(b);
    let goes_on = |(a, b): (&Control, &Control)| {
        let (label, value, selected) = (b.label.clone(), b.value.clone(), b.selected);
        like(&a.label, &label)
            && like(&a.value, &value)
            && Control { label, value, selected, ..a.clone() } == *b
    };
    let as_it_was = || {
        before.controls.len() == now.controls.len()
            && before.controls.iter().zip(&now.controls).all(goes_on)
            && before.files == now.files
    };
    !before.loading && page(before) == page(now) && !as_it_was()
}

/// Whether the window for files whose button was pressed is gone, with a file that it showed. Nothing for any other step.
fn taken(acted: &Acted, seen: &View) -> Option<bool> {
    let Action::Press(c) = &acted.action else { return None };
    acted.before.file_windows.iter().find(|w| w.open == c.id)?.files.as_ref()?;
    Some(seen.get(c.id).is_none())
}

/// Whether evidence could still come if we wait.
pub(crate) fn may_come(acted: &Acted, seen: &Seen, heard: &Heard) -> bool {
    if let Some(gone) = taken(acted, seen) {
        return !gone;
    }
    let by_word = by_word(acted);
    match acted.answer {
        Answer::Handled | Answer::Promised | Answer::Silent | Answer::PutBack => true,
        Answer::Told => !by_word && !already(acted) || heard.said(What::Handled(acted.ticket)),
        // Only that it isn't even shown can still change.
        Answer::Shown => !by_word && !matches!(look(&aim(&acted.action), seen), Look::AsAsked(_)),
    }
}

/// The receipt as soon as something tells what came of it.
pub(crate) fn told(acted: &Acted, seen: &Seen, heard: &Heard, changed: bool) -> Option<Receipt> {
    if heard.said(What::InPassword(acted.ticket)) {
        let words = "This key may have gone into a password field. Stop typing here and tell the person.";
        return Some(Receipt::Sent(Reason::new(words).done().stopping()));
    }
    Evidence::find(acted, seen, heard, changed).map(Receipt::Confirmed)
}

/// What is said if a key's page has the cursor in another field than the one it was meant for: it can have put it there before it took the key.
/// On a page, and where that field still is: a new page puts the cursor anywhere. The browser's own field stays, so the page's has to have been there
/// before. The name is told only if the agent may see it.
pub(crate) fn beside(acted: &Acted, seen: &View, told: &View) -> Option<String> {
    let Action::Keys(key, Some(at)) = &acted.action else { return None };
    let (now, _) = (seen.get(seen.focus?)?, seen.get(at.id)?);
    let there = at.in_page() || now.in_page() && acted.before.get(now.id).is_some();
    let field = now.id != at.id && (now.role.writes() || now.secure) && there;
    let sends = key.is("return");
    let name = told.get(now.id).filter(|c| !c.label.is_empty()).map(|c| format!(", \"{}\"", c.label));
    let (name, form) = (name.unwrap_or_default(), if sends { ", and can have sent its form" } else { "" });
    let words = format!("The cursor is in another field after it{name}. The key may have gone there{form}.");
    (field && (sends || key.puts())).then_some(words)
}

/// What is said of Return if its page went on, or draws that field anew. A form that is sent mostly does that before any look can find the
/// cursor in another field, and the system hears of it too late as well.
pub(crate) fn unseen(acted: &Acted, seen: &View) -> Option<String> {
    let Action::Keys(key, Some(at)) = &acted.action else { return None };
    let words = "The field it was meant for isn't there any more, so it can't be seen which one took it. It can have sent another form.";
    (key.is("return") && at.in_page() && seen.get(at.id).is_none()).then(|| words.to_owned())
}

/// The receipt when no evidence came.
pub(crate) fn unconfirmed(acted: &Acted, seen: &Seen, heard: &Heard, changed: bool) -> Receipt {
    let took = heard.said(What::Handled(acted.ticket)) || acted.answer == Answer::Handled;
    let said = match (look(&aim(&acted.action), seen), acted.answer) {
        (_, Answer::Silent) => {
            return Receipt::Sent(
                Reason::new("The app stopped answering, so it may or may not have happened.")
                    .done()
                    .stopping(),
            );
        }
        _ if taken(acted, seen) == Some(true) => {
            "The window for files took it and closed. Only the page can show that it has it."
        }
        (Look::Otherwise(words), _) => return Receipt::Failed(Reason::new(words).done()),
        (Look::AsAsked(_), _) if matches!(acted.action, Action::Write(..)) => {
            "The field shows the text, but its app may not have been told."
        }
        (Look::AsAsked(_), _) if already(acted) => "It already was selected.",
        (Look::AsAsked(_), _) => "It shows that, but its app may not have been told.",
        _ if took && changed => "The app took it. What the window shows now doesn't tell what came of it.",
        _ if took => "The app took it, and nothing visible changed.",
        _ if !changed => "The app didn't say it took it, and nothing visible changed.",
        _ => "The app didn't say it took it. The window changed afterwards, which may have another cause.",
    };
    Receipt::Sent(Reason::new(said).done())
}

/// Why there is no answer to what was read.
pub(crate) fn unread(why: Trouble) -> Receipt {
    match why {
        Trouble::Gone => failed(GONE),
        Trouble::Cannot(why) => failed(format!("It can't be read: {}.", why.trim_end_matches('.'))),
        _ => failed(HANGS),
    }
}
