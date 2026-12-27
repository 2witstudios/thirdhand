//! Questions to the person that go through the client: its request ends with the question, and the
//! person's answer comes with a new one. The work waits in between.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use engine::guard::{Ask, Question};
use serde_json::{Value, json};

use crate::host::Tool;
use crate::mcp::Connection;

/// No answer in this time is a no.
pub const PATIENCE: Duration = Duration::from_secs(60);
/// How long a stop or a cancelled call can go unnoticed while a question is open.
const NOTICE: Duration = Duration::from_millis(50);
/// The one question in a request for input.
const KEY: &str = "allow";

/// What a question is headed by.
pub fn heading(question: &Question) -> String {
    format!("Let an agent do this in {}?", flat(&question.app))
}

/// What it says below that, each thing on a line of its own.
pub fn words(question: &Question) -> String {
    let Question { window, risk, what, caller, .. } = question;
    let mut lines = vec![flat(what), format!("It {risk}.")];
    lines.extend((!window.is_empty()).then(|| format!("Window: {}", flat(window))));
    lines.extend((!caller.is_empty()).then(|| format!("Asked by: {}", flat(caller))));
    lines.join("\n")
}

/// Text from an app or an agent can't begin a line of ours.
fn flat(text: &str) -> String {
    text.chars().map(|c| if c.is_control() || "\u{2028}\u{2029}".contains(c) { ' ' } else { c }).collect()
}

/// A request that waits for an answer.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub(crate) id: Value,
    pub(crate) modern: bool,
}

/// One use of a tool, from the first request to the answer, through as many requests as it takes.
pub(crate) struct Talk {
    /// What brings a new request back to it.
    pub(crate) token: String,
    pub(crate) tool: Tool,
    state: Mutex<State>,
    bell: Condvar,
}

#[derive(Default)]
struct State {
    /// Whom to tell. Nobody while the client is asking its user.
    waiting: Option<Waiting>,
    /// What is being asked.
    question: Option<Question>,
    answer: Option<bool>,
    /// The answer to the tool, when nobody was there to be told.
    kept: Option<(String, bool)>,
    /// The client doesn't want it any more, or is gone.
    ended: bool,
}

impl Talk {
    pub(crate) fn new(token: String, tool: Tool, waiting: Waiting) -> Talk {
        let state = State { waiting: Some(waiting), ..State::default() };
        Talk { token, tool, state: Mutex::new(state), bell: Condvar::new() }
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

    /// Comes back with what the client's user said. Gives what to send at once, if anything.
    pub(crate) fn resume(&self, waiting: Waiting, responses: &Value) -> Option<Reply> {
        let mut state = self.state();
        if let Some((text, failed)) = state.kept.take() {
            return Some(Reply::Done { waiting, text, failed });
        }
        if let Some(question) = &state.question {
            let Some(action) = responses[KEY]["action"].as_str() else {
                // They have to ask again, or there would be nothing to go by.
                return Some(self.put(waiting, question));
            };
            state.answer = Some(action == "accept");
            state.question = None;
        }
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
                state.question = None;
                state.kept = Some((text, failed));
                None
            }
        }
    }

    /// Whether it is done and nobody was there to be told.
    pub(crate) fn kept(&self) -> bool {
        self.state().kept.is_some()
    }

    /// Whether a new request may still come for it.
    pub(crate) fn open(&self) -> bool {
        let state = self.state();
        !state.ended && (state.waiting.is_none() || state.question.is_some())
    }

    fn put(&self, waiting: Waiting, question: &Question) -> Reply {
        let message = format!("{}\n{}", heading(question), words(question));
        // Nothing to fill in: accepting it is the yes.
        let form = json!({"type": "object", "properties": {}});
        let params = json!({"mode": "form", "message": message, "requestedSchema": form});
        let requests = json!({KEY: {"method": "elicitation/create", "params": params}});
        Reply::Ask { waiting, result: json!({"inputRequests": requests, "requestState": self.token}) }
    }
}

/// Something to send for a tool.
pub(crate) enum Reply {
    Done { waiting: Waiting, text: String, failed: bool },
    Ask { waiting: Waiting, result: Value },
}

/// Asks through the client.
pub(crate) struct Through<'a, 'h> {
    pub(crate) connection: &'a Connection<'h>,
    pub(crate) talk: Arc<Talk>,
    pub(crate) patience: Duration,
}

impl Ask for Through<'_, '_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> bool {
        let end = Instant::now() + self.patience;
        let reply = {
            let mut state = self.talk.state();
            let Some(waiting) = state.waiting.take() else { return false };
            (state.question, state.answer) = (Some(question.clone()), None);
            self.talk.put(waiting, question)
        };
        self.connection.reply(reply);
        loop {
            // Looks at the state itself, so not while it is held.
            let too_late = over() || Instant::now() >= end;
            let mut state = self.talk.state();
            if too_late || state.answer.is_some() {
                state.question = None;
                return !too_late && state.answer == Some(true);
            }
            drop(self.talk.bell.wait_timeout(state, NOTICE).unwrap_or_else(PoisonError::into_inner));
        }
    }
}
