//! Questions to the person that go through the client, to where the agent's chat is: its request ends
//! with the question, and the answer comes with a new one. The work waits in between.
//!
//! What is sent and what counts as a yes is PurePoint's contract, told in `docs/questions.md`.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use engine::guard::{Ask, Question, Said};
use serde_json::{Value, json};

use crate::host::{OwnWindow, Tool};
use crate::mcp::Connection;
use crate::rpc::PERSON_ONLY;

/// No answer in this time, in our own window, is a no.
pub const PATIENCE: Duration = Duration::from_secs(60);
/// The same in a chat. PurePoint gives the person ten minutes; the rest is for its word to get here.
pub const IN_CHAT: Duration = Duration::from_secs(10 * 60 + 30);
/// How long a stop or a cancelled call can go unnoticed while a question is open.
const NOTICE: Duration = Duration::from_millis(50);
/// The one question in a request for input, and the one thing it asks for.
const KEY: &str = "allow";
/// Who gave an answer.
const ANSWERED_BY: &str = "dev.purepoint/answered-by";
/// Why there is none.
const UNANSWERED: &str = "dev.purepoint/unanswered";
/// The longest question and app name that a chat takes.
const LONGEST: (usize, usize) = (300, 100);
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

/// The whole question on one line, for a chat, which says itself who asks and on which machine.
/// Nothing if it doesn't fit: nobody can agree to what they weren't shown.
fn line(question: &Question) -> Option<String> {
    let Question { window, risk, what, .. } = question;
    let window = flat(window).replace(['“', '”'], "\"");
    let place = if window.is_empty() { String::new() } else { format!(", in the window “{window}”") };
    let line = format!("{} {}{place}. It {risk}.", heading(question), flat(what));
    (line.chars().count() <= LONGEST.0).then_some(line)
}

/// Text from an app or an agent can't begin a line of ours, nor turn it around or hide in it. The joiners
/// inside some emoji and names go as well: this is only for showing.
fn flat(text: &str) -> String {
    text.chars().map(|c| if c.is_control() || unseen(c) { ' ' } else { c }).collect()
}

/// Characters that have no shape of their own, and those that end a line or turn it around.
fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// What an answer that came through the client says. Only one with the person's name on it is theirs.
/// "job" isn't offered yet, so it is no yes.
fn said(responses: &Value) -> Said {
    let answer = &responses[KEY];
    let person = answer["_meta"][ANSWERED_BY] == "person";
    match answer["action"].as_str() {
        Some("accept") if person && answer["content"][KEY] == "once" => Said::Once,
        Some("decline") if person => Said::No,
        // The time was up, or whatever asked was stopped.
        Some("cancel") if ["timeout", "withdrawn"].iter().any(|w| answer["_meta"][UNANSWERED] == *w) => {
            Said::Nothing
        }
        _ => Said::Nobody,
    }
}

/// A request that waits for an answer.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub(crate) id: Value,
    pub(crate) modern: bool,
}

/// One use of a tool, from the first request to the answer, through as many requests as it takes.
pub(crate) struct Talk {
    pub(crate) number: u64,
    pub(crate) tool: Tool,
    state: Mutex<State>,
    bell: Condvar,
}

#[derive(Default)]
struct State {
    /// Whom to tell. Nobody while the client is asking its user.
    waiting: Option<Waiting>,
    /// What brings a new request back to it, once: every question has its own.
    token: Option<String>,
    answer: Option<Said>,
    /// The answer to the tool, when nobody was there to be told.
    kept: Option<(String, bool)>,
    /// The client doesn't want it any more, or is gone.
    ended: bool,
}

impl Talk {
    pub(crate) fn new(number: u64, tool: Tool, waiting: Waiting) -> Talk {
        let state = State { waiting: Some(waiting), ..State::default() };
        Talk { number, tool, state: Mutex::new(state), bell: Condvar::new() }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn end(&self) {
        self.state().ended = true;
        self.bell.notify_all();
    }

    pub(crate) fn ended(&self) -> bool {
        self.state().ended
    }

    /// Whether a new request with this token may come for it.
    pub(crate) fn holds(&self, token: &str) -> bool {
        let state = self.state();
        !state.ended && state.token.as_deref() == Some(token)
    }

    /// Comes back with what the person said, and uses the token up. Gives the tool's answer, if it is
    /// done already.
    pub(crate) fn resume(&self, waiting: Waiting, responses: &Value) -> Option<Reply> {
        let mut state = self.state();
        state.token = None;
        if let Some((text, failed)) = state.kept.take() {
            return Some(Reply::Done { waiting, text, failed });
        }
        state.answer = Some(said(responses));
        state.waiting = Some(waiting);
        self.bell.notify_all();
        None
    }

    /// The tool is done.
    pub(crate) fn finish(&self, text: String, failed: bool) -> Option<Reply> {
        let mut state = self.state();
        if state.ended {
            return None;
        }
        match state.waiting.take() {
            Some(waiting) => Some(Reply::Done { waiting, text, failed }),
            None => {
                state.kept = Some((text, failed));
                None
            }
        }
    }

    /// Whether it is done and nobody was there to be told.
    pub(crate) fn kept(&self) -> bool {
        self.state().kept.is_some()
    }
}

/// Something to send for a tool.
pub(crate) enum Reply {
    Done { waiting: Waiting, text: String, failed: bool },
    Ask { waiting: Waiting, result: Value },
}

/// Asks where the agent's chat is, or in our own window what can't be asked there.
pub(crate) struct Through<'a, 'h> {
    pub(crate) connection: &'a Connection<'h>,
    pub(crate) talk: Arc<Talk>,
    pub(crate) window: OwnWindow<'h>,
}

impl Ask for Through<'_, '_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        let Some(message) = line(question) else { return self.window.ask(question, over) };
        let end = Instant::now() + self.connection.in_chat();
        let token = self.connection.token();
        let result = json!({"inputRequests": {KEY: request(&message, &question.app)}, "requestState": token});
        let reply = {
            let mut state = self.talk.state();
            let Some(waiting) = state.waiting.take() else { return Said::Nobody };
            (state.token, state.answer) = (Some(token), None);
            Reply::Ask { waiting, result }
        };
        self.connection.reply(reply);
        loop {
            // Looks at the state itself, so not while it is held.
            if over() || Instant::now() >= end {
                return Said::Nothing;
            }
            let state = self.talk.state();
            if let Some(said) = state.answer {
                return said;
            }
            drop(self.talk.bell.wait_timeout(state, NOTICE).unwrap_or_else(PoisonError::into_inner));
        }
    }
}

/// A question that only the person can answer.
fn request(message: &str, app: &str) -> Value {
    let app = flat(app);
    let fits = !app.trim().is_empty() && app.chars().count() <= LONGEST.1;
    let mark = if fits { json!({"app": app}) } else { json!({}) };
    // A yes to a whole job would be a second word here.
    let allow = json!({"type": "string", "enum": ["once"]});
    let schema = json!({"type": "object", "properties": {KEY: allow}, "required": [KEY]});
    let params =
        json!({"mode": "form", "message": message, "requestedSchema": schema, "_meta": {PERSON_ONLY: mark}});
    json!({"method": "elicitation/create", "params": params})
}
