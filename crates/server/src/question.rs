//! Questions to the person, in our words: in our own window, or through the client to where the agent's chat is.
//!
//! What is sent there and what counts as a yes is in the crate `asking`, and told in `docs/questions.md`.

use std::time::Duration;

use asking::{Answer, Chat, Word, flat};
use engine::guard::{Ask, Question, Said};

use crate::host::OwnWindow;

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
    lines.join("\n")
}

/// The whole question on one line, for a chat. Nothing if it doesn't fit there.
fn line(question: &Question) -> Option<asking::Question> {
    let Question { window, risk, what, .. } = question;
    let window = flat(window).replace(['“', '”'], "\"");
    let place = if window.is_empty() { String::new() } else { format!(", in the window “{window}”") };
    let line = format!("{} {}{place}. It {risk}.", heading(question), flat(what));
    // A yes to a whole job would be a second word here.
    asking::Question::new(&line, &question.app, &[Word::Once])
}

/// Asks where the agent's chat is, or in our own window what can't be asked there.
pub(crate) struct Through<'a> {
    pub(crate) chat: &'a Chat<'a>,
    pub(crate) in_chat: Duration,
    pub(crate) window: OwnWindow<'a>,
}

impl Ask for Through<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        let Some(line) = line(question) else { return self.window.ask(question, over) };
        match self.chat.ask(&line, self.in_chat, over) {
            Answer::Said(Word::Once) => Said::Once,
            Answer::No => Said::No,
            Answer::Nothing => Said::Nothing,
            // No other word is offered.
            Answer::Nobody | Answer::Said(_) => Said::Nobody,
        }
    }
}
