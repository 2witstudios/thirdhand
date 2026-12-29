//! A question that stands in the program's own window and on the person's phones at once: the first answer that counts
//! ends it in both places. `docs/questions.md`, part 7.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::answer::{Answer, Why, Word};
use crate::question::{KEY, NOTICE, Talk};
use crate::signed::{Crypto, Key, OPEN, Signed};
use crate::tells::{NEWS, Tells};

const QUESTION: &str = "dev.thirdhand/question";
const KEYS: &str = "dev.thirdhand/keys";
/// In a client's answer: it heard that this question is over.
const ENDED: &str = "dev.thirdhand/ended";
/// All that a client which reads no more than this can tell its user.
const MESSAGE: &str = "An agent needs your leave. Answer on your phone, or in thirdhand's window on the PC.";
/// How long a yes in the window waits for the client's request, without which nobody would hear what was done.
const COMES_BACK: Duration = Duration::from_secs(10);

/// What ends a question that nobody has answered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stops {
    /// The person's stop.
    Stopped,
    /// The computer is locked.
    Locked,
}

/// What goes to the phones, and what is looked at while it is open.
#[allow(missing_debug_implementations)]
pub struct Phones<'a> {
    /// The question, which only this answers.
    pub question: &'a Signed,
    /// The phones that are connected now.
    pub keys: &'a dyn Fn() -> Vec<Key>,
    /// What the person said in the window. Only a yes and a no count.
    pub window: &'a dyn Fn() -> Option<Answer>,
    /// What stops it.
    pub stops: &'a dyn Fn() -> Option<Stops>,
    /// How long it is open, [`OPEN`] seconds at most.
    pub most: Duration,
}

/// What came back through the client.
enum Came {
    Yes(Word),
    No,
    /// It doesn't want an answer any more.
    Cancel,
    /// It heard of the end of the question with this ID.
    Heard(String),
    /// Nothing that counts.
    Wrong,
}

impl Phones<'_> {
    fn request(&self) -> Value {
        let allow = json!({"type": "string", "enum": self.question.offers()});
        let schema = json!({"type": "object", "properties": {KEY: allow}, "required": [KEY]});
        let keys: Vec<_> = (self.keys)().iter().map(|k| k.id().to_owned()).collect();
        json!({"method": "elicitation/create", "params": {"mode": "form", "message": MESSAGE,
            "requestedSchema": schema, "_meta": {QUESTION: self.question.text(), KEYS: keys}}})
    }

    fn read(&self, answer: &Value, crypto: &dyn Crypto) -> Came {
        // `_meta` is everybody's, so what else is in it means nothing.
        let known = |all: &serde_json::Map<_, _>| {
            all.keys().all(|k| ["action", "content", "_meta"].contains(&String::as_str(k)))
        };
        // What isn't known can spoil a yes, and never a no.
        if answer["action"] == "decline" {
            return Came::No;
        }
        if !answer.as_object().is_some_and(known) {
            return Came::Wrong;
        }
        match answer["action"].as_str() {
            Some("accept") => {
                let yes = self.question.yes(answer, &(self.keys)(), crypto).map(|(word, _)| word);
                yes.map_or(Came::Wrong, Came::Yes)
            }
            Some("cancel") => match answer["_meta"].get(ENDED) {
                None => Came::Cancel,
                Some(id) => id.as_str().map_or(Came::Wrong, |id| Came::Heard(id.to_owned())),
            },
            _ => Came::Wrong,
        }
    }
}

impl<C> Talk<C> {
    /// Asks at the phones and in the window at once, and waits. `token` and `send` are as for [`Talk::ask`].
    pub(crate) fn ask_phones(
        &self,
        phones: &Phones<'_>,
        crypto: &dyn Crypto,
        token: &dyn Fn() -> String,
        send: &dyn Fn(Tells),
    ) -> Answer {
        let end = Instant::now() + phones.most.min(Duration::from_secs(OPEN));
        let Some(asks) = self.puts(phones.request(), token(), None) else {
            return Answer::Unanswered(Why::Nobody);
        };
        send(Tells::Asks(asks));
        let ended = |how| {
            let (told, heard) = channel();
            send(Tells::Ended(phones.question.id().to_owned(), how, Some(told)));
            // Before the step, if that is quick. The window stands there until then, and a no in it counts.
            let _ = heard.recv_timeout(NEWS);
        };
        let stopped = || match (phones.stops)() {
            Some(Stops::Stopped) => Some(("stopped", Why::Withdrawn)),
            Some(Stops::Locked) => Some(("locked", Why::Locked)),
            None => None,
        };
        let said = loop {
            if self.ended() {
                return Answer::Unanswered(Why::Withdrawn);
            }
            if let Some((how, why)) = stopped() {
                ended(how);
                return Answer::Unanswered(why);
            }
            match (phones.window)() {
                Some(yes @ Answer::Yes(_)) => break yes,
                Some(Answer::No) => {
                    ended("window");
                    return Answer::No;
                }
                _ => {}
            }
            if Instant::now() >= end {
                ended("time");
                return Answer::Unanswered(Why::Timeout);
            }
            match self.came().map(|answer| phones.read(&answer, crypto)) {
                Some(Came::Yes(word)) => {
                    ended("phone");
                    return (phones.window)().filter(|a| *a == Answer::No).unwrap_or(Answer::Yes(word));
                }
                Some(Came::No) => {
                    ended("phone");
                    return Answer::Unanswered(Why::Refused);
                }
                Some(Came::Cancel) => return Answer::Unanswered(Why::Nobody),
                // It goes on in the window, and the request that brought this waits.
                Some(Came::Heard(_) | Came::Wrong) | None => self.rests(NOTICE),
            }
        };
        ended("window");
        let end = Instant::now() + COMES_BACK;
        // What crossed it came before the client heard, and is as good as its word that it did.
        while !self.waits() {
            if self.ended() {
                return Answer::Unanswered(Why::Withdrawn);
            }
            if let Some((_, why)) = stopped() {
                return Answer::Unanswered(why);
            }
            if Instant::now() >= end {
                return Answer::Unanswered(Why::Nobody);
            }
            self.rests(NOTICE);
        }
        // One that says that it heard, or a yes that crossed the window's. That the yes is wrong doesn't matter, since it
        // isn't the one that counts. Without either, the request has waited since a wrong answer.
        let hears = |answer: Value| match phones.read(&answer, crypto) {
            Came::Heard(id) => id == phones.question.id(),
            _ => answer["action"] == "accept",
        };
        if !self.came().is_none_or(hears) {
            return Answer::Unanswered(Why::Nobody);
        }
        // Locked at the last moment, it doesn't count either.
        stopped().map_or(said, |(_, why)| Answer::Unanswered(why))
    }
}
