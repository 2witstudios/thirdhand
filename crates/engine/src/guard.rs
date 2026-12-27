//! The only way to an action. [`Hands::act`](crate::hands::Hands::act) takes a [`Permit`], and nothing
//! outside this file can make one.
//!
//! A verdict comes from who is asking (trust), what the person agreed to beforehand (a job) and what
//! will really happen (the step, as the app names it).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::hands::{Action, App, Kind, Moment, Ticket};
use crate::job::Job;
use crate::risk::{self, Risk};
use crate::text::clip;
use crate::view::{Id, Role, View};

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

/// What an agent without any trust hears.
pub(crate) const OFF: &str = "Agents may not use apps on this computer.";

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

    /// The leave in a permit that wasn't used, for the same question once more.
    pub(crate) fn unspent(self) -> Option<Yes> {
        let Leave { question, basis, .. } = *self.0;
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
    /// What keys would act on: the control they go to, and what is selected.
    on: Vec<(Id, String)>,
}

/// What the person said to a question. A yes to more than the one step, such as to a job, will be a
/// word of its own here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    /// Yes, this once.
    Once,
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
            Said::Once | Said::Nothing => {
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

/// Leave to do what one question asks, from the person or from a permit that wasn't used.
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
            Err(OFF.to_owned())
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
        if let Some(why) = forbidden(&app, &action) {
            return Verdict::Never(why.to_owned());
        }
        let (mut basis, mut asked) = (Basis::Ordinary, None);
        match risk::of(&app, &action, view, marked) {
            None => {}
            Some(_) if caller.trust == Trust::Full => basis = Basis::Full,
            Some((risk, what)) => {
                let window = view.controls.iter().find(|c| matches!(c.role, Role::Window | Role::Dialog));
                let question = Question {
                    app: app.name.clone(),
                    window: window.map_or(String::new(), |w| clip(&w.label, 100)),
                    risk,
                    what,
                    caller: clip(&caller.name, 40),
                    on: under(&action, view),
                };
                basis = if let Some(yes) = yes.filter(|y| y.question == question) {
                    yes.basis
                } else if caller.job.as_ref().is_some_and(|j| j.covers(&app, risk, now)) {
                    Basis::Job
                } else {
                    return Verdict::Ask(question);
                };
                asked = Some(question);
            }
        }
        let ticket = Ticket(self.given.fetch_add(1, Ordering::Relaxed));
        Verdict::Go(Permit(Box::new(Leave { app, action, ticket, basis, question: asked })))
    }

    /// Asks the person. An error is what to tell the agent.
    pub fn ask(
        &self,
        person: &dyn Ask,
        question: Question,
        over: &dyn Fn() -> bool,
    ) -> Result<Yes, &'static str> {
        match person.ask(&question, over) {
            Said::Once if !over() => Ok(Yes { question, basis: Basis::Person }),
            said => Err(said.no()),
        }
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

/// Keys act on whatever is selected, which the person can change while they think.
fn under(action: &Action, view: &View) -> Vec<(Id, String)> {
    let Action::Keys(_, at) = action else { return Vec::new() };
    let selected = view.controls.iter().filter(|c| c.selected);
    at.iter().chain(selected).map(|c| (c.id, c.label.clone())).collect()
}

/// What nobody's trust allows.
fn forbidden(app: &App, action: &Action) -> Option<&'static str> {
    let secret = "thirdhand doesn't type passwords. Ask the person to.";
    match action {
        Action::Write(c, _) | Action::Set(c, _) if c.secure => Some(secret),
        // Keys that go somewhere else or send what the person typed there are judged as such.
        Action::Keys(chord, Some(c))
            if c.secure && !["tab", "return", "escape"].contains(&chord.key.as_str()) =>
        {
            Some(secret)
        }
        Action::Start(_) if !app.running && !app.installed => {
            Some("It isn't where apps are installed, so it won't be opened.")
        }
        _ => None,
    }
}
