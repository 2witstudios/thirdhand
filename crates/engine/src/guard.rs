//! The only way to an action. [`Hands::act`](crate::hands::Hands::act) takes a [`Permit`], and nothing
//! outside this file can make one.
//!
//! A verdict comes from who is asking (trust), what the person agreed to beforehand (a job) and what
//! will really happen (the step, as the app names it).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::hands::{Action, App, Kind, Moment, Ticket};
use crate::job::Job;
use crate::risk::{self, Found, Risk};
use crate::text::{clip, plainly};
use crate::view::{Role, Tick, View};

/// How far the person trusts an agent. Ordered: a child gets the lower of its own and its parent's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Trust {
    /// It has no tools.
    Off,
    /// The person is asked about risky steps.
    #[default]
    Ask,
    /// Nothing asks.
    Full,
}

/// Who is asking, as the server found out. Nothing an agent or a window says ends up here.
#[derive(Clone, Debug, Default)]
pub struct Caller {
    /// For the person to read. The agent chose it, so it proves nothing.
    pub name: String,
    /// How far it is trusted.
    pub trust: Trust,
    /// The only apps it may use, by the system's names for them, if its role lists them.
    pub only: Option<Vec<String>>,
    /// What the person agreed to beforehand.
    pub job: Option<Job>,
}

/// Leave to do one thing, once. Only [`Guard`] makes them, and doing the thing uses them up.
#[derive(Debug)]
pub struct Permit(Box<Leave>);

#[derive(Debug)]
struct Leave {
    app: App,
    action: Action,
    ticket: Ticket,
    basis: Basis,
    /// What it answers, if it was more than an ordinary step.
    question: Option<Question>,
}

/// Why something was allowed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Basis {
    /// It is an ordinary step.
    Ordinary,
    /// A job the person approved covers it.
    Job,
    /// The person was asked, and said yes.
    Person,
    /// The agent has the person's full trust.
    Full,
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

    /// Why it was given.
    pub fn basis(&self) -> Basis {
        self.0.basis
    }

    /// Gives it back unspent, for the leave it came from. That is good for the very same thing again.
    pub(crate) fn unspent(self) -> Option<Yes> {
        let Leave { basis, question, .. } = *self.0;
        question.map(|question| Yes { question, basis })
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
    /// What will happen, in the app's words.
    pub what: String,
    /// Who asks.
    pub caller: String,
    /// Which control it is about, all that was read of it, and what the fields around it hold. If any of
    /// that changes, it is another question.
    exactly: u64,
}

/// The person, as far as the engine can reach them.
pub trait Ask: Sync {
    /// Puts a question to the person, and is true only if they said yes. No answer in a minute is a no.
    /// Gives up as soon as `over` is true.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> bool;
}

/// Leave that was given for one question: the person's yes, or a job's. Only an answer makes one.
#[derive(Debug)]
pub struct Yes {
    question: Question,
    basis: Basis,
}

/// What the guard says.
#[derive(Debug)]
pub enum Verdict {
    /// Go on, with this.
    Go(Permit),
    /// The person has to decide.
    Ask(Question),
    /// Not at any level of trust, or not for this agent.
    Never(String),
}

/// Judges every action there is.
#[derive(Debug, Default)]
pub struct Guard {
    given: AtomicU64,
}

impl Guard {
    /// Whether an agent may use an app at all.
    pub fn admits(&self, caller: &Caller, app: &App) -> Result<(), String> {
        let named = |only: &Vec<String>| only.iter().any(|k| k.eq_ignore_ascii_case(&app.key));
        if caller.trust == Trust::Off {
            Err("Agents may not use apps on this computer.".to_owned())
        } else if matches!(app.kind, Kind::Unknown | Kind::OffLimits) {
            Err(format!("{app} is off limits to agents."))
        } else if !caller.only.as_ref().is_none_or(named) {
            Err(format!("{app} isn't one of the apps this agent may use."))
        } else {
            Ok(())
        }
    }

    /// Judges one action by what the window shows now. `marked`: the agent itself calls it risky.
    /// `yes`: the person's answer, which counts for the very same question only.
    pub fn judge(&self, caller: &Caller, case: Case<'_>, yes: Option<&Yes>) -> Verdict {
        let Case { app, action, view, marked, now } = case;
        if let Err(why) = self.admits(caller, &app) {
            return Verdict::Never(why);
        }
        if let Some(why) = forbidden(&app, &action, view) {
            return Verdict::Never(why.to_owned());
        }
        let (mut basis, mut question) = (Basis::Ordinary, None);
        if let Some(found) = risk::of(&app, &action, view, marked) {
            let asked = asking(&app, &action, view, &found, &caller.name);
            basis = if caller.trust == Trust::Full {
                Basis::Full
            } else if let Some(yes) = yes.filter(|y| y.question == asked) {
                yes.basis
            } else if caller.job.as_ref().is_some_and(|j| j.covers(&app, &found.risks, now)) {
                Basis::Job
            } else {
                return Verdict::Ask(asked);
            };
            question = Some(asked);
        }
        let ticket = Ticket(self.given.fetch_add(1, Ordering::Relaxed));
        Verdict::Go(Permit(Box::new(Leave { app, action, ticket, basis, question })))
    }

    /// Asks the person.
    pub fn ask(&self, person: &dyn Ask, question: Question, over: &dyn Fn() -> bool) -> Option<Yes> {
        (person.ask(&question, over) && !over()).then_some(Yes { question, basis: Basis::Person })
    }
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
    /// The time, for a job that ends.
    pub now: Moment,
}

/// The question a risky step comes to.
fn asking(app: &App, action: &Action, view: &View, found: &Found, caller: &str) -> Question {
    let control = action.control();
    let around =
        control.or(view.focus.and_then(|f| view.get(f))).map_or(&view.controls[..], |c| view.around(c.id));
    let mut all = DefaultHasher::new();
    control.map(|c| c.id).hash(&mut all);
    if let Action::Pick { option, .. } = action {
        option.id.hash(&mut all);
    }
    found.exactly.hash(&mut all);
    // What the person sees around it: all of a small window; of a large one what is set and chosen, which
    // is what it would be done to. The rest of a large window changes by itself.
    let small = around.len() <= risk::SMALL;
    for c in around {
        let set = c.role.writes() || c.role == Role::Popup || c.tick.is_some() || c.selected;
        if small || set {
            (c.id, &c.value, c.tick.map(|t| t == Tick::On), c.selected).hash(&mut all);
        }
        if small {
            c.label.hash(&mut all);
        }
    }
    Question {
        app: clip(&plainly(&app.name), 60),
        window: around.first().map_or(String::new(), |w| clip(&plainly(&w.label), 100)),
        risk: found.risk(),
        what: found.what.clone(),
        caller: clip(&plainly(caller), 40),
        exactly: all.finish(),
    }
}

/// What nobody's trust allows.
fn forbidden(app: &App, action: &Action, view: &View) -> Option<&'static str> {
    let secret = "thirdhand doesn't type passwords. Ask the person to.";
    match action {
        Action::Write(c, _) | Action::Set(c, _) if c.secure => Some(secret),
        // Keys that go somewhere else or send what the person typed there are judged as such.
        Action::Keys(chord, Some(c))
            if c.secure && !["tab", "return", "escape"].contains(&chord.key.as_str()) =>
        {
            Some(secret)
        }
        // Edit > Paste types as well as any keys do.
        Action::Menu(item) if view.focus.is_some_and(|f| view.get(f).is_none()) && risk::pastes(item) => {
            Some("The cursor is somewhere that isn't shown, so nothing is pasted. Click the field first.")
        }
        Action::Menu(_) if view.focus.and_then(|f| view.get(f)).is_some_and(|c| c.secure) => Some(
            "The cursor is in a password field, where thirdhand does nothing. Click somewhere else first.",
        ),
        Action::Start(_) if !app.running && !app.installed => {
            Some("It isn't where apps are installed, so it won't be opened.")
        }
        _ => None,
    }
}
