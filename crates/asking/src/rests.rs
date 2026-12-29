//! A question that nobody answered in its time rests: nothing can be agreed to until the person opens it again.

use std::sync::PoisonError;
use std::time::Duration;

use serde_json::{Value, json};

use crate::answer::{Answer, Why, said};
use crate::question::{KEY, Talk, Waiting};
use crate::rpc::PERSON_ONLY;
use crate::tells::{How, Reply, Tells};

/// The question that is open or rests, so that both sides mean the same one.
pub(crate) const ID: &str = "dev.thirdhand/id";
/// It isn't what it was when the person saw it last.
pub(crate) const CHANGED: &str = "dev.thirdhand/changed";
const RESTS: &str = "dev.thirdhand/rests";
/// The person opens it, or fetches what came of it.
const AGAIN: &str = "dev.thirdhand/again";
const ENDED: &str = "dev.thirdhand/ended";
/// How long a stop can go unnoticed while nothing can be done anyway.
const NOTICE: Duration = Duration::from_millis(500);
/// How many tokens are remembered that have been used, so that whoever brings one hears that the question goes on.
const PAST: usize = 100;

/// Where a use of a tool is with its question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    /// The person can answer it.
    Open,
    /// They can open it, or say no.
    Rests,
    /// There is none, or it is over.
    Over,
}

/// Why a question rests.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resting {
    /// Nobody answered it in its time.
    Time,
    /// Another agent is at work in the app.
    App,
}

/// What came of a question while it rested.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rested {
    /// The person wants to see it. That is no answer: it has to be asked anew.
    Opened,
    /// It is over. Never a yes.
    Over(Answer),
}

/// What becomes of a request that came back to a question.
pub(crate) enum Back {
    /// The tool goes on, and answers it.
    Goes,
    /// This is its answer already.
    Told(Reply),
    /// It doesn't fit, and changes nothing.
    Refused(Waiting),
}

impl<C> Talk<C> {
    /// Takes what came with this token, by whom, and whether their questions can rest. An error is why whoever brought
    /// it isn't listened to: then the person couldn't be asked.
    pub(crate) fn resume(
        &self,
        token: &str,
        waiting: Waiting,
        given: &Value,
        caller: Result<(C, bool), String>,
    ) -> Back {
        let mut state = self.state();
        let answer = said(given, &state.offers);
        let mark = |key| Some(&given[KEY]["_meta"][key]).filter(|id| !id.is_null());
        let (again, ended) = (mark(AGAIN), mark(ENDED));
        let now = state.token.as_deref() == Some(token);
        let fits = match state.phase {
            // A no counts whenever it comes.
            Phase::Open | Phase::Rests if !now => state.waiting.is_none() && answer == Answer::No,
            Phase::Over => now,
            Phase::Rests if again.is_some() => {
                again.is_some_and(|id| *id == state.id) && matches!(caller, Ok((_, true)))
            }
            Phase::Open | Phase::Rests => again.is_none() && ended.is_none(),
        };
        if !fits {
            return Back::Refused(waiting);
        }
        let opens = state.phase == Phase::Rests && again.is_some();
        state.asked = None;
        let used = state.token.take();
        state.past.extend(used);
        let over = state.past.len().saturating_sub(PAST);
        state.past.drain(..over);
        if let Some(done) = state.kept.take() {
            return Back::Told(Reply::Done { waiting, done });
        }
        state.waiting = Some(waiting);
        // Too late, and nothing they could have seen since: it rests on, under a new token.
        let late = matches!(answer, Answer::Yes(_) | Answer::Unanswered(Why::Timeout));
        if state.phase == Phase::Rests && late {
            self.bell.notify_all();
            return Back::Goes;
        }
        state.opened = opens;
        match caller {
            Ok((caller, _)) => {
                state.caller = Some(caller);
                state.answer = Some(answer).filter(|_| !opens);
                let rests = state.rests && answer == Answer::Unanswered(Why::Timeout);
                state.phase = if rests || opens { Phase::Rests } else { Phase::Over };
            }
            Err(why) => {
                (state.answer, state.refused) = (Some(Answer::Unanswered(Why::Nobody)), Some(why));
                state.phase = Phase::Over;
            }
        }
        self.bell.notify_all();
        Back::Goes
    }

    /// Whether this token was ever good for it, as long as its question can rest.
    pub(crate) fn knew(&self, token: &str) -> bool {
        let state = self.state();
        !state.ended && state.rests && state.past.iter().any(|t| t == token)
    }

    /// Whether it does nothing until the person opens its question.
    pub(crate) fn is_resting(&self) -> bool {
        self.state().phase == Phase::Rests
    }

    /// Waits until the person opens the question that has just had no answer, or it is over. `late`: it has rested for as
    /// long as it may.
    pub(crate) fn rest(
        &self,
        why: Resting,
        late: &dyn Fn() -> bool,
        over: &dyn Fn() -> bool,
        token: &dyn Fn() -> String,
        send: &dyn Fn(Tells),
    ) -> Rested {
        let mut told = false;
        let why = match why {
            Resting::Time => "time",
            Resting::App => "app",
        };
        let (end, how) = loop {
            // These look at the state themselves, so not while it is held.
            if over() || self.ended() {
                break (Why::Withdrawn, How::Stopped);
            }
            if late() {
                break (Why::Timeout, How::Time);
            }
            let mut state = self.state();
            if std::mem::take(&mut state.opened) {
                state.phase = Phase::Over;
                return Rested::Opened;
            }
            if let Some(answer) = state.answer.take() {
                state.phase = Phase::Over;
                return Rested::Over(answer);
            }
            state.phase = Phase::Rests;
            let says = if let Some(waiting) = state.waiting.take() {
                let (id, token) = (token(), token());
                let result = nothing_to_answer(&id, why, &token);
                (state.id, state.token) = (id, Some(token));
                Tells::Asks(Reply::Ask { waiting, result })
            } else if told {
                drop(self.bell.wait_timeout(state, NOTICE).unwrap_or_else(PoisonError::into_inner));
                continue;
            } else {
                Tells::Ended(state.id.clone(), How::Rests)
            };
            drop(state);
            told = true;
            send(says);
        };
        let mut state = self.state();
        state.phase = Phase::Over;
        let ended = (state.waiting.is_none() && !state.ended).then(|| state.id.clone());
        drop(state);
        if let Some(id) = ended {
            send(Tells::Ended(id, how));
        }
        Rested::Over(Answer::Unanswered(end))
    }
}

/// What a request gets whose question rests. None of the words of the question are in it.
fn nothing_to_answer(id: &str, why: &str, token: &str) -> Value {
    let schema = json!({"type": "object", "properties": {}});
    let params = json!({"mode": "form", "message": "", "requestedSchema": schema,
        "_meta": {PERSON_ONLY: {}, RESTS: {"id": id, "why": why}}});
    json!({"inputRequests": {KEY: {"method": "elicitation/create", "params": params}}, "requestState": token})
}
