//! Questions to the person, in our words: in our own window, or through the client to where the agent's chat is.
//!
//! What is sent there and what counts as a yes is in the crate `asking`, and told in `docs/questions.md`.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use asking::{Answer, Button, Chat, Place, Rule, Why, Word, flat};
use engine::guard::{Ask, Question, Said};
use engine::place::Site;
use engine::rules::{Caller, Where};

use crate::host::{Calls, OwnWindow};

pub use asking::IN_CHAT;

/// No answer in this time, in our own window, is a no.
pub const PATIENCE: Duration = Duration::from_secs(60);
/// The most of one step that our own window shows.
const SHOWN: usize = 1000;

/// What a question is headed by.
pub fn heading(question: &Question) -> String {
    format!("Let an agent do this in {}?", flat(&question.app))
}

/// What it says below that, each thing on a line of its own.
pub fn words(question: &Question) -> String {
    let Question { window, risk, what, caller, .. } = question;
    let more = what.chars().count().saturating_sub(SHOWN);
    let mut what: String = flat(what).chars().take(SHOWN).collect();
    if more > 0 {
        what += &format!("… and {more} more characters");
    }
    let mut lines = vec![what, format!("It {risk}.")];
    lines.extend((!window.is_empty()).then(|| format!("Window: {}", flat(window))));
    lines.extend((!caller.is_empty()).then(|| format!("Asked by: {}", flat(caller))));
    lines.extend(longer(question).map(|(_, words)| words.to_owned()));
    lines.join("\n")
}

/// The button for a yes that holds longer, with what the window says of it. Nothing if the window has only the two others:
/// "Don't allow", which Return and Escape press, and "Allow once". It answers [`Said::Job`].
pub fn longer(question: &Question) -> Option<(&'static str, &'static str)> {
    question.for_job.as_ref()?;
    Some(if question.until_closed {
        let words =
            "“Allow until it closes” ends when the program that asks closes, and after at most 12 hours.";
        ("Allow until it closes", words)
    } else {
        ("Allow for this job", "“Allow for this job” ends when the agent's job does.")
    })
}

/// The whole question on one line, for a chat. Nothing if it doesn't fit there.
fn line(question: &Question) -> Option<asking::Question> {
    let Question { window, risk, what, .. } = question;
    let window = flat(window).replace(['“', '”'], "\"");
    let place = if window.is_empty() { String::new() } else { format!(", in the window “{window}”") };
    let line = format!("{} {}{place}. It {risk}.", heading(question), flat(what));
    let mut asked = asking::Question::new(&line, &question.app)?;
    if question.for_job.is_some() {
        asked = asked.for_the_job();
    }
    Some(match rule(question) {
        Some(rule) if question.always.is_some() => asked.for_good(rule),
        Some(rule) => asked.never(rule),
        None => asked,
    })
}

/// The rule that "always" and "never" to this make.
fn rule(question: &Question) -> Option<Rule> {
    let made = question.always.as_ref().or(question.never.as_ref())?;
    let place = match made.place.as_ref()? {
        Where::App(id) => Place::App(id.clone(), question.app.clone()),
        Where::Site(Site::Host(host)) => Place::Site(host.clone()),
        _ => return None,
    };
    let button = made.control.clone().map(|control| Button { control, exactly: made.exactly.clone() });
    Some(match made.what {
        Some(what) => Rule::Both(what.word().to_owned(), place, button),
        None => Rule::Place(place),
    })
}

/// Asks where the agent's chat is, or in our own window what can't be asked there.
pub(crate) struct Through<'a> {
    pub(crate) chat: &'a Chat<'a, Calls>,
    pub(crate) in_chat: Duration,
    pub(crate) window: OwnWindow<'a>,
    /// What came with their last answer.
    pub(crate) newest: Mutex<Option<Caller>>,
}

impl Ask for Through<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        let Some(line) = line(question) else { return self.window.ask(question, over) };
        let answer = self.chat.ask(&line, self.in_chat, over);
        if let Some(calls) = self.chat.newest() {
            // Who doesn't speak for the person any more brings neither their answer nor their rules.
            if !calls.speaks_for_person {
                return Said::Unanswered(Why::Nobody.words());
            }
            *self.newest.lock().unwrap_or_else(PoisonError::into_inner) = Some(calls.caller);
        }
        match answer {
            Answer::Yes(Word::Once) => Said::Once,
            Answer::Yes(Word::Job) => Said::Job,
            Answer::Yes(Word::Always) => Said::Always,
            Answer::No => Said::No,
            Answer::Unanswered(why) => Said::Unanswered(why.words()),
        }
    }

    fn newest(&self) -> Option<Caller> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}
