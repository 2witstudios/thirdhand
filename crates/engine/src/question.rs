//! What the person is asked, and what they said.

use crate::asking::Exactly;
use crate::deed::Offer;
use crate::hands::App;
use crate::risk::Risk;
use crate::rules::{Caller, Level, Rule};
use crate::table::Table;
use crate::text::{clip, plainly};
use crate::view::Id;

/// What the person is asked. The app's own words are in it: show them as text, never as anything else.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Question {
    /// The app it would happen in.
    pub app: String,
    /// The title of the window it is about.
    pub window: String,
    /// What sort of step it is.
    pub risk: Risk,
    /// If that is [`Risk::Unclear`]: what its name says that it may come to.
    pub hint: Option<&'static str>,
    /// All that is agreed to, in the app's words, sums of money first. It says so if something didn't fit.
    pub what: String,
    /// How that begins: what is done, where, for how much and to whom. The rest is what goes along.
    pub first: String,
    /// Who asks.
    pub caller: String,
    /// What "always" would allow, if it can be said. Whoever asks keeps it, and sends it with the next call.
    pub always: Option<Rule>,
    /// What "for this job" would allow, if it can be said and there is a job. Only then it is offered.
    pub for_job: Option<Rule>,
    /// Whether the job is a program's connection: the yes ends when that closes, and after
    /// [`AT_MOST`](crate::rules::AT_MOST).
    pub until_closed: bool,
    /// What "never" would forbid, if it can be said. Whoever asks keeps it, like "always".
    pub never: Option<Rule>,
    /// Why there is no "always", if there is none: "it is about money".
    pub each_time: Option<&'static str>,
    /// Whether it rested, and something else is there now than when it was first asked.
    pub changed: bool,
    /// What a yes allows for the rest of this call: being on a website, in an app or in front.
    pub(crate) now: Option<Rule>,
    /// The choices that it is the first to ask about.
    pub(crate) open: Vec<Id>,
    /// Stands for everything it is about: words, fields, ticks, what is chosen and selected.
    pub(crate) exactly: Exactly,
}

/// What an "always" to a file is for. Short, as a chat shows 300 characters and the whole path is among them.
const ALWAYS: &str = ". “Always” is for all files right in that folder, on this website";

impl Question {
    /// What a lasting yes would be for besides this very step. `folder`: where the files are that it gives a website.
    pub(crate) fn lasts(&self, folder: bool) -> String {
        if self.for_job.as_ref().is_some_and(|r| r.control.is_some()) {
            let lasts = if self.until_closed { "until it closes" } else { "for this job" };
            return format!(". A yes {lasts} is one to this button also with other things filled in");
        }
        let folder = folder && self.always.is_some();
        if folder { ALWAYS.to_owned() } else { String::new() }
    }

    /// Whether both are about being somewhere, or both about a step.
    pub(crate) fn is_alike(&self, other: &Question) -> bool {
        (self.risk == Risk::New) == (other.risk == Risk::New)
    }

    /// Whether a yes to this is one to that, which would be asked now.
    pub(crate) fn still(&self, now: &Question) -> bool {
        // What is read is made of what was judged, and has the clocks in it.
        let Question { exactly, open, what, first, always, for_job, never, each_time, changed, .. } =
            now.clone();
        let same = Question {
            exactly,
            open,
            what,
            first,
            always,
            for_job,
            never,
            each_time,
            changed,
            ..self.clone()
        };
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
    /// No answer, and this is why, without a full stop.
    Unanswered(&'static str),
    /// Nothing yet. It rests, and can still be [opened](Ask::rests).
    Rests,
    /// They opened a question that rested, which is no answer to it: it is judged anew, and then asked.
    Opened,
}

impl Said {
    /// Why nothing is done.
    pub(crate) fn no(self) -> String {
        let why = match self {
            Said::No => {
                return "The person was asked and didn't allow it. Don't look for another way.".into();
            }
            Said::Once | Said::Job | Said::Always | Said::Nothing | Said::Rests | Said::Opened => {
                "The person was asked and didn't answer in time"
            }
            Said::Nobody => "The person couldn't be asked",
            Said::Unanswered(why) => why,
        };
        format!("{why}. Without their yes this isn't done. Don't look for another way.")
    }
}

/// The person, as far as the engine can reach them.
pub trait Ask {
    /// Puts a question to the person, for as long as they have where it is asked. Gives up as soon as
    /// `over` is true.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said;

    /// Waits for as long as a question may rest that they gave no answer to. [`Said::Opened`] once they want to see it, and
    /// anything else is the end of it. Nothing of it can be agreed to meanwhile, and other agents may use the app.
    /// `busy`: they did open it, and another agent was at work there.
    fn rests(&self, _busy: bool, _over: &dyn Fn() -> bool) -> Said {
        Said::Nothing
    }

    /// The rules that came along with their last answer, if any did. From then on they hold, and none from before.
    fn newest(&self) -> Option<Caller> {
        None
    }

    /// Whether the system lets us use this app, or what the agent hears if not. Asked before anything is done with it, and once
    /// the rules let the agent in. It may have the person allow it first, until `over` is true, in the way that fits the level.
    /// True if that took a while, so that what was known before may not be so any more.
    fn allows(&self, _app: &App, _level: Level, _over: &dyn Fn() -> bool) -> Result<bool, String> {
        Ok(false)
    }
}

/// What to ask the person, with what can be said of any step.
pub(crate) fn question(
    table: &Table,
    app: &App,
    risk: Risk,
    what: String,
    offer: Offer,
    exactly: Exactly,
) -> Question {
    let Caller { name, job, until_closed, .. } = table.caller();
    let mut question = Question {
        app: plainly(&app.name),
        window: String::new(),
        risk,
        hint: None,
        first: what.clone(),
        what,
        caller: clip(&plainly(name), 40),
        changed: false,
        always: offer.always,
        for_job: offer.for_job.filter(|_| job.is_some()),
        until_closed: *until_closed,
        never: offer.never,
        each_time: offer.each_time,
        now: None,
        open: Vec::new(),
        exactly,
    };
    let was = table.rested.as_ref().filter(|was| was.is_alike(&question));
    question.changed = was.is_some_and(|was| !was.exactly.still(&question.exactly));
    question
}
