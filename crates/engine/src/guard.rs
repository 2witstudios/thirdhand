//! The only way to an action. [`Hands::act`](crate::hands::Hands::act) takes a [`Permit`], and nothing
//! outside this file can make one.
//!
//! A verdict comes from who is asking (trust), what the person agreed to beforehand (a job, a habit) and
//! what will really happen (the step, as the app names it). Whatever isn't known to be harmless is asked.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::asking::{self, Exactly};
use crate::hands::{Action, App, Kind, Moment, Ticket};
use crate::job::Job;
use crate::money::amounts;
use crate::names;
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::risk::{self, Risk};
use crate::says::scope;
use crate::text::{clip, plainly};
use crate::view::{Control, Role, View};

/// How far the person trusts an agent. Ordered: a child gets the lower of its own and its parent's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Trust {
    /// It has no tools.
    Off,
    /// The person is asked about every step that isn't known to be harmless.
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
    /// The [`Question::habit`] of each question the person doesn't want to be asked again. Kept by the
    /// platform, since it outlives the engine.
    pub habits: Vec<String>,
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
    /// The job that counted it.
    job: Option<Job>,
}

/// Why something was allowed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Basis {
    /// It is known to be harmless.
    Ordinary,
    /// The person said not to ask about this button any more.
    Habit,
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

    /// The person's yes in a permit that wasn't used, for the same question once more. A job gets its count
    /// back, and is asked again: it can have ended in the meantime.
    pub(crate) fn unspent(self) -> (Action, Option<Yes>) {
        let Leave { question, basis, job, action, .. } = *self.0;
        job.iter().for_each(Job::unused);
        (action, question.filter(|_| basis == Basis::Person).map(|question| Yes { question, always: false }))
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
    /// If the person may say not to ask again about this very button: what to keep, and to hand back in
    /// [`Caller::habits`]. Readable, so that they can look through what they allowed and take it back. There
    /// is none for a step that is risky by name, may send off a text, or can't be read.
    pub habit: Option<String>,
    /// Stands for everything it is about: words, fields, ticks, what is chosen and selected.
    exactly: Exactly,
}

impl Question {
    /// Whether a yes to this is one to that, which would be asked now.
    fn still(&self, now: &Question) -> bool {
        // What is read is made of what was judged, and has the clocks in it.
        let same = Question { exactly: now.exactly.clone(), what: now.what.clone(), ..self.clone() };
        same == *now && self.exactly.still(&now.exactly)
    }
}

/// What the person said to a question. A yes to a whole job will be a word of its own here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    /// Yes, this once.
    Once,
    /// Yes, and don't ask again: whoever asked keeps the question's [`habit`](Question::habit) from now on.
    /// Only for a question that has one; to any other it is a yes for this once.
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
            Said::Once | Said::Always | Said::Nothing => {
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
    question: Question,
    always: bool,
}

impl Yes {
    /// What needn't be asked again from now on.
    pub(crate) fn habit(&self) -> Option<&String> {
        self.question.habit.as_ref().filter(|_| self.always)
    }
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
        if let Some(why) = forbidden(&app, &action, view) {
            return Verdict::Never(why.to_owned());
        }
        let (mut basis, mut asked, mut job) = (Basis::Ordinary, None, None);
        if let Some(found) = risk::of(&app, &action, view, marked) {
            let question = Question {
                app: plainly(&app.name),
                window: title(&app, &action, view),
                risk: found.risks[0],
                what: asking::words(&app, &action, view, &found),
                caller: clip(&plainly(&caller.name), 40),
                habit: found.habit.as_ref().map(|h| serde_json::json!(h).to_string()),
                exactly: Exactly::of(&app, &action, view, &found, now),
            };
            basis = if caller.trust == Trust::Full {
                Basis::Full
            } else if yes.is_some_and(|y| y.question.still(&question)) {
                Basis::Person
            } else if question.habit.as_ref().is_some_and(|h| caller.habits.contains(h)) {
                Basis::Habit
            } else if let Some(covers) =
                caller.job.as_ref().filter(|j| j.covers(&app, &costs(&found, &question), now))
            {
                job = Some(covers.clone());
                Basis::Job
            } else {
                return Verdict::Ask(question);
            };
            asked = Some(question);
        }
        let ticket = Ticket(self.given.fetch_add(1, Ordering::Relaxed));
        Verdict::Go(Permit(Box::new(Leave { app, action, ticket, basis, question: asked, job })))
    }

    /// Asks the person. An error is what to tell the agent.
    pub fn ask(
        &self,
        person: &dyn Ask,
        question: Question,
        over: &dyn Fn() -> bool,
    ) -> Result<Yes, &'static str> {
        match person.ask(&question, over) {
            Said::Once | Said::Always if over() => Err(Said::Nothing.no()),
            Said::Once => Ok(Yes { question, always: false }),
            Said::Always => Ok(Yes { question, always: true }),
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

/// The risks a job has to cover: a sum of money in the question is one, whatever the step is called.
fn costs(found: &risk::Found, question: &Question) -> Vec<Risk> {
    let mut risks = found.risks.clone();
    if !amounts(&question.what).is_empty() && !risks.contains(&Risk::Pay) {
        risks.push(Risk::Pay);
    }
    risks
}

/// The title of the window it is about.
fn title(app: &App, action: &Action, view: &View) -> String {
    let around = scope(app, view, action.control());
    let window = around.iter().find(|c| matches!(c.role, Role::Window | Role::Dialog));
    window.map_or(String::new(), |w| clip(&plainly(&w.label), 100))
}

/// What nobody's trust allows.
fn forbidden(app: &App, action: &Action, view: &View) -> Option<&'static str> {
    let secret = |c: &Control| c.secure || c.role.writes() && names::password(&c.label);
    if let Action::Start(_) = action
        && !app.running
        && !app.installed
    {
        return Some("It isn't where apps are installed, so it won't be opened.");
    }
    // A menu can type as well as any keys do, whatever its item is called.
    if let (Action::Menu(_), Cursor::In(c)) = (action, cursor(view))
        && secret(&c)
    {
        return Some(
            "The cursor is in a password field, where thirdhand does nothing. Click somewhere else first.",
        );
    }
    reach(app, action, view).iter().find_map(|thing| match thing {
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
    })
}
