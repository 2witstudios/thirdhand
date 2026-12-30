//! What the person is asked, and what they said.

use std::sync::atomic::{AtomicBool, Ordering};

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
    /// How much of `what`, at its end, comes after what a lasting yes would be for, and whether the files' folder is known.
    pub(crate) lasts: (usize, bool),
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
    /// `what`, and what a yes would be for besides this step where the person can give one for `longer`, or `always`.
    pub fn told(&self, longer: bool, always: bool) -> String {
        let yes = if self.until_closed { "until it closes" } else { "for this job" };
        let (after, folder) = self.lasts;
        let lasts = match self.for_job.as_ref().is_some_and(|r| r.control.is_some()) {
            true if longer => format!(". A yes {yes} is one to this button also with other things filled in"),
            false if always && folder && self.always.is_some() => ALWAYS.to_owned(),
            _ => String::new(),
        };
        let (before, after) = self.what.split_at(self.what.len().saturating_sub(after));
        [before, &lasts, after].concat()
    }

    /// Whether a yes to this is one to that, which would be asked now.
    pub(crate) fn still(&self, now: &Question) -> bool {
        // What is read is made of what was judged, and has the clocks in it. So is the window's name.
        let named = Question { window: now.window.clone(), lasts: now.lasts, ..self.clone() };
        let Question { exactly, open, what, first, always, for_job, never, each_time, .. } = now.clone();
        let same = Question { exactly, open, what, first, always, for_job, never, each_time, ..named };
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
    /// Nobody was asked, since another question is open.
    Busy,
    /// No answer, and this is why, without a full stop.
    Unanswered(&'static str),
}

impl Said {
    /// Why nothing is done.
    pub(crate) fn no(self) -> String {
        let why = match self {
            Said::No => {
                return "The person was asked and didn't allow it. Don't look for another way.".into();
            }
            Said::Busy => return BUSY.into(),
            Said::Once | Said::Job | Said::Always | Said::Nothing => {
                "The person was asked and didn't answer in time"
            }
            Said::Nobody => "The person couldn't be asked",
            Said::Unanswered(why) => why,
        };
        format!("{why}. Without their yes this isn't done. Don't look for another way.")
    }
}

/// It says nothing of the other one.
const BUSY: &str = "Another question to the person is open, so this step couldn't be asked about. It wasn't done. Try again \
    once that one is over. It can take 10 minutes or more.";

/// The person, as far as the engine can reach them.
pub trait Ask: Sync {
    /// Puts a question to the person, for as long as they have where it is asked. Gives up as soon as
    /// `over` is true.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said;

    /// The rules that came along with their last answer, if any did. From then on they hold, and none from before.
    fn newest(&self) -> Option<Caller> {
        None
    }

    /// Another step begins: the one they were last asked about is done, or won't be.
    fn settled(&self) {}

    /// Whether the system lets us use this app, or what the agent hears if not. Asked before anything is done with it, and once
    /// the rules let the agent in. It may have the person allow it first, until `over` is true, in the way that fits the level.
    /// True if that took a while, so that what was known before may not be so any more.
    fn allows(&self, _app: &App, _level: Level, _over: &dyn Fn() -> bool) -> Result<bool, String> {
        Ok(false)
    }
}

/// The person, with a note at the chair while a question to them is open.
pub(crate) struct Asking<'a> {
    pub(crate) person: &'a dyn Ask,
    pub(crate) note: &'a AtomicBool,
}

impl Ask for Asking<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        self.note.store(true, Ordering::SeqCst);
        let said = self.person.ask(question, over);
        self.note.store(false, Ordering::SeqCst);
        said
    }

    fn newest(&self) -> Option<Caller> {
        self.person.newest()
    }

    fn settled(&self) {
        self.person.settled();
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.person.allows(app, level, over)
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
    Question {
        app: plainly(&app.name),
        window: String::new(),
        risk,
        hint: None,
        first: what.clone(),
        what,
        lasts: (0, false),
        caller: clip(&plainly(name), 40),
        always: offer.always,
        for_job: offer.for_job.filter(|_| job.is_some()),
        until_closed: *until_closed,
        never: offer.never,
        each_time: offer.each_time,
        now: None,
        open: Vec::new(),
        exactly,
    }
}
