//! The only way to an action. [`Hands::act`](crate::hands::Hands::act) takes a [`Permit`], and nothing
//! outside this file can make one.
//!
//! A verdict comes from what will really happen (the step, as the app names it) and from the one [`Table`] of rules.
//! What no rule can change is here as well: what is off limits, and that no password is typed.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::asking::{self, Exactly, Words};
use crate::deed::{PERSON, barred, deed, never, offer, yes_to};
use crate::hands::{Action, App, Moment, Ticket};
use crate::money::amounts;
use crate::names;
use crate::place::{Place, Site};
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::risk::{self, Found, Risk};
use crate::rules::{Answer, Rule, What, Where};
use crate::says::scope;
use crate::table::{Button, Deed, Need, Ruling, Table};
use crate::text::{clip, plainly};
use crate::told::reading;
use crate::view::{Control, Role, View};

/// Leave to do one thing, once. Only [`Guard`] makes them, and doing the thing uses them up.
#[derive(Debug)]
pub struct Permit(Box<Leave>);

#[derive(Debug)]
struct Leave {
    app: App,
    action: Action,
    ticket: Ticket,
    by: Vec<String>,
    /// What the person said yes to, if it was that.
    yes: Option<Box<Question>>,
}

impl Permit {
    /// The app it is for.
    pub fn app(&self) -> &App {
        &self.0.app
    }

    /// The one thing it allows.
    pub fn action(&self) -> &Action {
        &self.0.action
    }

    /// The number the app's answer comes back with.
    pub fn ticket(&self) -> Ticket {
        self.0.ticket
    }

    /// The rules that let it through, by their names: those of a level, such as `ask/change`, those that came with
    /// the call, and `person` or `job` for what the person said themselves.
    pub fn by(&self) -> &[String] {
        &self.0.by
    }

    /// The person's yes in a permit that wasn't used, for the same question once more.
    pub(crate) fn unspent(self) -> (Action, Option<Yes>) {
        let Leave { yes, action, .. } = *self.0;
        (action, yes.map(|question| Yes { question, said: Said::Once }))
    }
}

/// What the person is asked. The app's own words are in it: show them as text, never as anything else.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Question {
    /// The app it would happen in.
    pub app: String,
    /// The title of the window it is about.
    pub window: String,
    /// What sort of step it is.
    pub risk: Risk,
    /// All that is agreed to, in the app's words, sums of money first. It says so if something didn't fit.
    pub what: String,
    /// Who asks.
    pub caller: String,
    /// What "always" would allow, if it can be said. Whoever asks keeps it, and sends it with the next call.
    pub always: Option<Rule>,
    /// What "for this job" would allow, if it can be said.
    pub for_job: Option<Rule>,
    /// What a yes allows for the rest of this call: being on a website, in an app or in front.
    now: Option<Rule>,
    /// Stands for everything it is about: words, fields, ticks, what is chosen and selected.
    exactly: Exactly,
}

impl Question {
    /// Whether a yes to this is one to that, which would be asked now.
    fn still(&self, now: &Question) -> bool {
        // What is read is made of what was judged, and has the clocks in it.
        let Question { exactly, what, always, for_job, .. } = now.clone();
        let same = Question { exactly, what, always, for_job, ..self.clone() };
        same == *now && self.exactly.still(&now.exactly)
    }
}

/// What the person said to a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    /// Yes, this once.
    Once,
    /// Yes, for as long as the agent is at this job. To a question that can't have it, a yes for this once.
    Job,
    /// Yes, and from now on: whoever asked keeps [`Question::always`]. The same.
    Always,
    /// No.
    No,
    /// Nothing, in the time they had.
    Nothing,
    /// They couldn't be asked.
    Nobody,
}

impl Said {
    /// Why nothing is done.
    fn no(self) -> &'static str {
        match self {
            Said::No => "The person was asked and didn't allow it. Don't look for another way.",
            Said::Once | Said::Job | Said::Always | Said::Nothing => {
                "The person was asked and didn't answer, which counts as a no. Don't look for another way."
            }
            Said::Nobody => "The person couldn't be asked, which counts as a no. Don't look for another way.",
        }
    }
}

/// The person, as far as the engine can reach them.
pub trait Ask: Sync {
    /// Puts a question to the person, for as long as they have where it is asked. Gives up as soon as
    /// `over` is true.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said;
}

/// The person's leave to do what one question asks.
#[derive(Debug)]
pub struct Yes {
    question: Box<Question>,
    said: Said,
}

impl Yes {
    /// Whether it was to being somewhere, and not to a step.
    pub(crate) fn is_for_all_steps(&self) -> bool {
        self.question.now.is_some()
    }
}

impl Table {
    /// Takes in what the person said yes to.
    pub(crate) fn hear(&mut self, yes: &Yes) {
        let Question { now, always, for_job, .. } = &*yes.question;
        now.iter().for_each(|rule| self.agreed(rule.clone(), false));
        let (more, job) = match yes.said {
            Said::Job => (for_job, true),
            Said::Always => (always, false),
            _ => (&None, false),
        };
        more.iter().for_each(|rule| self.agreed(rule.clone(), job));
    }
}

/// What the guard says.
#[derive(Debug)]
pub enum Verdict {
    /// Go on, with this.
    Go(Permit),
    /// The person has to decide.
    Ask(Box<Question>),
    /// Not for this agent, or not for any.
    Never(No),
}

/// Why something isn't done, whoever says yes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct No {
    /// For the agent.
    pub why: String,
    /// The rules that say so.
    pub by: Vec<String>,
}

impl No {
    pub(crate) fn new(why: impl Into<String>, by: &str) -> No {
        No { why: why.into(), by: vec![by.to_owned()] }
    }
}

/// Judges every action there is.
#[derive(Debug, Default)]
pub struct Guard {
    given: AtomicU64,
}

impl Guard {
    /// Whether an agent may be in an app, or on a page in it, and read it. Which rules say so.
    pub(crate) fn enters(&self, table: &Table, app: &App, place: &Place) -> Result<Vec<String>, Verdict> {
        match barred(table, app) {
            Some(no) => Err(Verdict::Never(no)),
            None => arrives(table, app, &reading(app, place)),
        }
    }

    /// Judges one action by what the window shows now. `marked`: the agent itself calls it risky.
    /// `yes`: the person's answer, which counts for the very same question only.
    pub fn judge(&self, table: &Table, case: Case<'_>, yes: Option<&Yes>) -> Verdict {
        let Case { app, action, view, marked, now } = case;
        let go = |app, action, by, yes| {
            let ticket = Ticket(self.given.fetch_add(1, Ordering::Relaxed));
            Verdict::Go(Permit(Box::new(Leave { app, action, ticket, by, yes })))
        };
        // Closing a list that we opened is tidying up. A question for it would first close the list, and so on.
        if let Action::Fold(_) = action {
            return go(app, action, vec![TIDIES.to_owned()], None);
        }
        if let Some(no) = barred(table, &app) {
            return Verdict::Never(no);
        }
        let found = risk::of(&app, &action, view, marked);
        let deed = deed(&app, &action, view, found.as_ref());
        // Being there comes first, and is asked by itself: until then nothing of the place is told, not even why
        // something can't be done there. Where it goes is a part of the step, and told with the whole address.
        // Who may not read a place does nothing there: what it copied or found would tell.
        // A rule for one button says nothing of the place around it.
        let button = Button::default();
        let there = Deed { whats: vec![What::See], to: Vec::new(), button, ..deed.clone() };
        if let Err(verdict) = arrives(table, &app, &there) {
            return verdict;
        }
        if let Some(no) = forbidden(&app, &action, view) {
            return Verdict::Never(no);
        }
        let mut ruling = table.rule(&deed);
        let words = |found: &Found| asking::words(&app, &action, view, found);
        let (mut what, mut more) = (None, None);
        // A sum of money in the question is a risk, whatever the step is called, and part of what "always" was said to.
        if let Some(found) = found.as_ref().filter(|_| !deed.whats.contains(&What::Pay)) {
            let words = words(found);
            let whole = words.whole;
            let pays = Deed { whats: [&deed.whats[..], &[What::Pay]].concat(), ..deed.clone() };
            let pays = table.rule(&pays);
            if !amounts(&words.text).is_empty() && (pays.answer == Answer::Never || !table.knows(&deed)) {
                let button = |r: &Rule| r.control.is_some();
                more = (ruling.open.len() == 1)
                    .then(|| (offer(&ruling, &deed, marked, whole).0.filter(button), None));
                ruling = pays;
            }
            what = Some(words);
        }
        let mut said = None;
        match ruling.answer {
            Answer::Allow => {}
            Answer::Never => return Verdict::Never(never(&app, &ruling)),
            Answer::Ask => {
                // Harmless by itself, and a rule wants it asked.
                let found = found.unwrap_or_else(|| Found::new(Risk::Ruled, risk::called(&action)));
                // Being in front or on a website is so for the steps after it as well.
                let stays = |need: &Need| match need.what {
                    None => !matches!(need.spot, Where::Site(Site::Untold) | Where::AnySite),
                    what => what == Some(What::Front),
                };
                let Words { text: mut what, whole } = what.unwrap_or_else(|| words(&found));
                let (always, for_job) = more.unwrap_or_else(|| offer(&ruling, &deed, marked, whole));
                if table.caller().job.is_some() && for_job.as_ref().is_some_and(|r| r.control.is_some()) {
                    what += ". A yes for this job is one to this button also with other things filled in";
                }
                let question = Question {
                    app: plainly(&app.name),
                    window: title(&app, &action, view),
                    risk: found.risks[0],
                    what,
                    caller: clip(&plainly(&table.caller().name), 40),
                    now: ruling.open.iter().find(|n| stays(n)).map(|need| yes_to(need, None)),
                    always,
                    for_job,
                    exactly: Exactly::of(&app, &action, view, &found, now),
                };
                if !yes.is_some_and(|y| y.question.still(&question)) {
                    return Verdict::Ask(Box::new(question));
                }
                ruling.by = [ruling.lets, vec![PERSON.to_owned()]].concat();
                said = Some(Box::new(question));
            }
        }
        go(app, action, ruling.by, said)
    }

    /// Asks the person. An error is what to tell the agent.
    pub fn ask(
        &self,
        person: &dyn Ask,
        question: Box<Question>,
        over: &dyn Fn() -> bool,
    ) -> Result<Yes, &'static str> {
        match person.ask(&question, over) {
            Said::Once | Said::Job | Said::Always if over() => Err(Said::Nothing.no()),
            said @ (Said::Once | Said::Job | Said::Always) => Ok(Yes { question, said }),
            said => Err(said.no()),
        }
    }
}

/// Whether an agent may be in all these places, one after another: one question is about one of them. The rules that
/// say so.
fn arrives(table: &Table, app: &App, deed: &Deed) -> Result<Vec<String>, Verdict> {
    let ruling = table.rule(deed);
    let need = match (ruling.answer, ruling.open.first()) {
        (Answer::Ask, Some(need)) => need.clone(),
        (Answer::Never, _) => return Err(Verdict::Never(never(app, &ruling))),
        _ => return Ok(ruling.by),
    };
    let reads = need.what.is_some();
    let (what, risk) = match &need.spot {
        Where::Site(site) if reads => (format!("read {site}"), Risk::New),
        Where::Site(site) => (format!("open and use {site}"), Risk::New),
        // It gives itself that name.
        _ => (format!("{} {}", if reads { "read" } else { "use" }, risk::quoted(&app.name)), Risk::Ruled),
    };
    let one = Ruling { open: vec![need.clone()], ..ruling };
    let (always, for_job) = offer(&one, deed, false, true);
    Err(Verdict::Ask(Box::new(Question {
        app: plainly(&app.name),
        window: String::new(),
        risk,
        what,
        caller: clip(&plainly(&table.caller().name), 40),
        exactly: Exactly::place(app, &need.spot),
        now: Some(yes_to(&need, None)),
        always,
        for_job,
    })))
}

/// What is about to be done, and what the guard may go by.
#[derive(Debug)]
pub struct Case<'a> {
    /// The app.
    pub app: App,
    /// What will be done, with the control as the app shows it.
    pub action: Action,
    /// The window, as last read.
    pub view: &'a View,
    /// Whether the agent itself calls it risky.
    pub marked: bool,
    /// The time, for the clocks that a window shows.
    pub now: Moment,
}

/// The title of the window it is about.
fn title(app: &App, action: &Action, view: &View) -> String {
    let around = scope(app, view, action.control());
    let window = around.iter().find(|c| matches!(c.role, Role::Window | Role::Dialog));
    window.map_or(String::new(), |w| clip(&plainly(&w.label), 100))
}

/// What no rule allows.
fn forbidden(app: &App, action: &Action, view: &View) -> Option<No> {
    let secret = |c: &Control| c.secure || c.role.writes() && names::password(&c.label);
    if let Action::Start(_) = action
        && !app.running
        && !app.installed
    {
        return Some(No::new(
            "It isn't where apps are installed, so it won't be opened.",
            "always/installed",
        ));
    }
    // A menu can type as well as any keys do, whatever its item is called.
    if let (Action::Menu(_), Cursor::In(c)) = (action, cursor(view))
        && secret(&c)
    {
        let why =
            "The cursor is in a password field, where thirdhand does nothing. Click somewhere else first.";
        return Some(No::new(why, PASSWORDS));
    }
    let why = reach(app, action, view).iter().find_map(|thing| match thing {
        Thing::Written(Cursor::In(c)) | Thing::Set(c, _) | Thing::Picked { of: c, .. } if secret(c) => {
            Some("thirdhand doesn't type passwords. Ask the person to.")
        }
        // Another computer's screen, or a field in a frame: whatever has the cursor there, it isn't told.
        Thing::Written(Cursor::In(c)) if !c.role.acts() || c.role == Role::Image => Some(
            "The cursor is in something thirdhand can't see into, so nothing is typed. Click a field first.",
        ),
        Thing::Written(Cursor::Unseen) => {
            Some("The cursor is somewhere that isn't shown, so nothing is typed. Click the field first.")
        }
        _ => None,
    });
    why.map(|why| No::new(why, PASSWORDS))
}

/// No list of options that we opened stays open.
const TIDIES: &str = "always/tidies";
/// Nothing is typed into a password field, nor where it can't be told whether it is one.
const PASSWORDS: &str = "always/passwords";
