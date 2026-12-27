//! A question to the person that goes through the client, to where the agent's chat is, and a use of a tool that waits
//! for its answer.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::Done;
use crate::rpc::PERSON_ONLY;

/// How long to wait in a chat. PurePoint gives the person ten minutes; the rest is for its word to get here.
pub const IN_CHAT: Duration = Duration::from_secs(10 * 60 + 30);
/// How long a stop or a cancelled call can go unnoticed while a question is open.
const NOTICE: Duration = Duration::from_millis(50);
/// The one question in a request for input, and the one thing it asks for.
const KEY: &str = "allow";
/// Who gave an answer.
const ANSWERED_BY: &str = "dev.purepoint/answered-by";
/// Why there is none.
const UNANSWERED: &str = "dev.purepoint/unanswered";
/// The longest question that a chat takes, in characters.
pub const LONGEST_QUESTION: usize = 300;
/// That, and the longest app name.
const LONGEST: (usize, usize) = (LONGEST_QUESTION, 100);

/// How far a yes reaches. One that the question didn't offer is no answer to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    /// Yes, this once.
    Once,
    /// Yes, for all of this job.
    Job,
    /// Yes, and don't ask again.
    Always,
}

impl Word {
    fn text(self) -> &'static str {
        match self {
            Word::Once => "once",
            Word::Job => "job",
            Word::Always => "always",
        }
    }
}

/// What came back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// The person said yes, this far.
    Yes(Word),
    /// The person said no. "Never" comes as this too: whoever showed the question keeps it, as the rule it brought.
    No,
    /// Neither. That allows nothing, and isn't a no by them.
    Unanswered(Why),
}

/// Why there is no answer from the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// The time was up.
    Timeout,
    /// Whatever asked was stopped, or something asked before it got no yes.
    Withdrawn,
    /// Their chat can't show a plan.
    Plan,
    /// The question had a mistake in it, which is ours.
    Invalid,
    /// The call had asked too much already.
    Limit,
    /// They couldn't be asked, or nothing shows that the answer is theirs.
    Nobody,
}

impl Why {
    const ALL: [(Why, &'static str); 5] = [
        (Why::Timeout, "timeout"),
        (Why::Withdrawn, "withdrawn"),
        (Why::Plan, "plan"),
        (Why::Invalid, "invalid"),
        (Why::Limit, "limit"),
    ];

    /// What came back for it. A word that isn't known is no answer either.
    fn read(word: &Value) -> Why {
        Why::ALL.iter().find(|(_, w)| word == w).map_or(Why::Nobody, |(why, _)| *why)
    }

    /// What the agent hears, without a full stop.
    pub fn words(self) -> &'static str {
        match self {
            Why::Timeout => "The person was asked and didn't answer in time",
            Why::Withdrawn => "The question was withdrawn before the person answered it",
            Why::Plan => "The person's chat can't show a whole plan, so they weren't asked",
            Why::Invalid => "The person wasn't asked, because this tool made a mistake in the question",
            Why::Limit => "The person wasn't asked, because this call had asked too many questions already",
            Why::Nobody => "The person couldn't be asked",
        }
    }
}

/// The rule that an "always" or "never" makes, without its answer: for a kind of step, a place, or both.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Rule {
    /// This kind of step, anywhere.
    Step(String),
    /// Everything in this place.
    Place(Place),
    /// This kind of step in this place, and only with this button if one is named.
    Both(String, Place, Option<Button>),
}

/// One button.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Button {
    /// Its name, as the app shows it.
    pub control: String,
    /// All that was filled in, chosen and standing around it, for an "always". It is never cut.
    pub exactly: Option<String>,
}

/// Where a rule counts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Place {
    /// An app: the system's own name for it, and the one it shows, which any program can choose.
    App(String, String),
    /// A website, by its exact host.
    Site(String),
}

impl Rule {
    fn shown(&self) -> Value {
        let (what, place, button) = match self {
            Rule::Step(what) => (Some(what), None, None),
            Rule::Place(place) => (None, Some(place), None),
            Rule::Both(what, place, button) => (Some(what), Some(place), button.as_ref()),
        };
        let mut rule = match place {
            None => json!({}),
            Some(Place::App(id, name)) => json!({"app": id, "app_name": flat(name)}),
            Some(Place::Site(host)) => json!({"site": host}),
        };
        for (name, value) in [
            ("what", what),
            ("control", button.map(|b| &b.control)),
            ("exactly", button.and_then(|b| b.exactly.as_ref())),
        ] {
            if let Some(value) = value {
                rule[name] = json!(value);
            }
        }
        rule
    }
}

/// A question that a chat can show whole.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Question {
    message: String,
    app: String,
    job: bool,
    always: bool,
    rule: Option<Rule>,
}

impl Question {
    /// On one line, about this app, if any. The chat says itself who asks and on which machine. Nothing if it doesn't
    /// fit: nobody can agree to what they weren't shown. It offers a yes for this once.
    pub fn new(message: &str, app: &str) -> Option<Question> {
        let fits = message.chars().count() <= LONGEST.0;
        let (message, app) = (flat(message), flat(app));
        fits.then_some(Question { message, app, job: false, always: false, rule: None })
    }

    /// Offers a yes for all of this job as well.
    #[must_use]
    pub fn for_the_job(mut self) -> Question {
        self.job = true;
        self
    }

    /// Offers "always" and "never" as well, unless the app's name is one that couldn't be shown. Either makes this
    /// rule; whoever shows the question tells the person what it says, and keeps it.
    #[must_use]
    pub fn for_good(mut self, rule: Rule) -> Question {
        self.always = true;
        self.never(rule)
    }

    /// Offers "never" as well, and not "always".
    #[must_use]
    pub fn never(mut self, rule: Rule) -> Question {
        // Any program can choose the name that it shows, and the person decides by it.
        let fits = |name: &str| !name.trim().is_empty() && name.chars().count() <= LONGEST.1;
        self.rule = Some(rule).filter(|r| match r {
            Rule::Place(Place::App(_, name)) | Rule::Both(_, Place::App(_, name), _) => fits(&flat(name)),
            _ => true,
        });
        self.always &= self.rule.is_some();
        self
    }

    fn offers(&self) -> Vec<Word> {
        let more = [(self.job, Word::Job), (self.always, Word::Always)];
        std::iter::once(Word::Once).chain(more.into_iter().filter(|w| w.0).map(|w| w.1)).collect()
    }

    /// As it is sent. Only the person can answer it.
    fn request(&self) -> Value {
        let app = &self.app;
        let fits = !app.trim().is_empty() && app.chars().count() <= LONGEST.1;
        let mut mark = if fits { json!({"app": app}) } else { json!({}) };
        if let Some(rule) = &self.rule {
            mark["rule"] = rule.shown();
        }
        let offers: Vec<&str> = self.offers().into_iter().map(Word::text).collect();
        // Being somewhere, and nothing else: the chat puts that in its own words, from the rule.
        let message = if matches!(self.rule, Some(Rule::Place(_))) { "" } else { &self.message };
        let allow = json!({"type": "string", "enum": offers});
        let schema = json!({"type": "object", "properties": {KEY: allow}, "required": [KEY]});
        let params = json!({"mode": "form", "message": message, "requestedSchema": schema,
            "_meta": {PERSON_ONLY: mark}});
        json!({"method": "elicitation/create", "params": params})
    }
}

/// Text from an app or an agent can't begin a line of ours, nor turn it around or hide in it. The joiners
/// inside some emoji and names go as well: this is only for showing.
pub fn flat(text: &str) -> String {
    text.chars().map(|c| if c.is_control() || unseen(c) { ' ' } else { c }).collect()
}

/// Characters that have no shape of their own, and those that end a line or turn it around.
fn unseen(c: char) -> bool {
    // Among them letters and marks that fonts draw as nothing: names that differ only in one look the same.
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// What an answer that came through the client says. Only one with the person's name on it is theirs, and only what was
/// offered is one.
fn said(responses: &Value, offers: &[Word]) -> Answer {
    let answer = &responses[KEY];
    let person = answer["_meta"][ANSWERED_BY] == "person";
    match answer["action"].as_str() {
        Some("accept") if person => {
            let word = offers.iter().find(|w| answer["content"][KEY] == w.text());
            word.map_or(Answer::Unanswered(Why::Nobody), |w| Answer::Yes(*w))
        }
        Some("decline") if person => Answer::No,
        Some("cancel") => Answer::Unanswered(Why::read(&answer["_meta"][UNANSWERED])),
        _ => Answer::Unanswered(Why::Nobody),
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
    state: Mutex<State>,
    bell: Condvar,
}

#[derive(Default)]
struct State {
    /// Whom to tell. Nobody while the client is asking its user.
    waiting: Option<Waiting>,
    /// The request that the open question went back to. Its client can still cancel it.
    asked: Option<Value>,
    /// What brings a new request back to it, once: every question has its own.
    token: Option<String>,
    /// What the open question offers, and what came back.
    offers: Vec<Word>,
    answer: Option<Answer>,
    /// Why what came back didn't count.
    refused: Option<String>,
    /// The answer to the tool, when nobody was there to be told.
    kept: Option<Done>,
    /// The client doesn't want it any more, or is gone.
    ended: bool,
}

impl Talk {
    pub(crate) fn new(number: u64, waiting: Waiting) -> Talk {
        let state = State { waiting: Some(waiting), ..State::default() };
        Talk { number, state: Mutex::new(state), bell: Condvar::new() }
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

    /// Whether its open question went back to this request.
    pub(crate) fn asked(&self, id: &Value) -> bool {
        self.state().asked.as_ref() == Some(id)
    }

    /// Comes back with what the person said, and uses the token up. Gives the tool's answer, if it is
    /// done already. An error is why whoever brought it isn't listened to: then the person couldn't be asked.
    pub(crate) fn resume(&self, waiting: Waiting, responses: Result<&Value, String>) -> Option<Reply> {
        let mut state = self.state();
        (state.token, state.asked) = (None, None);
        if let Some(done) = state.kept.take() {
            return Some(Reply::Done { waiting, done });
        }
        state.answer =
            Some(responses.as_ref().map_or(Answer::Unanswered(Why::Nobody), |r| said(r, &state.offers)));
        state.refused = responses.err();
        state.waiting = Some(waiting);
        self.bell.notify_all();
        None
    }

    /// The tool is done.
    pub(crate) fn finish(&self, mut done: Done) -> Option<Reply> {
        let mut state = self.state();
        if let Some(why) = state.refused.take() {
            done = Done {
                text: format!("{why} The answer that came with it doesn't count.\n\n{}", done.text),
                ..done
            };
        }
        if state.ended {
            return None;
        }
        match state.waiting.take() {
            Some(waiting) => Some(Reply::Done { waiting, done }),
            None => {
                state.kept = Some(done);
                None
            }
        }
    }

    /// Whether it is done and nobody was there to be told.
    pub(crate) fn kept(&self) -> bool {
        self.state().kept.is_some()
    }

    /// Puts a question to the person and waits. `token` brings the answer back here, and `send` tells the client.
    fn ask(
        &self,
        question: &Question,
        token: String,
        most: Duration,
        over: &dyn Fn() -> bool,
        send: &dyn Fn(Reply),
    ) -> Answer {
        let end = Instant::now() + most;
        let result = json!({"inputRequests": {KEY: question.request()}, "requestState": token});
        let reply = {
            let mut state = self.state();
            let Some(waiting) = state.waiting.take() else { return Answer::Unanswered(Why::Nobody) };
            (state.token, state.answer) = (Some(token), None);
            state.asked = Some(waiting.id.clone());
            state.offers = question.offers();
            Reply::Ask { waiting, result }
        };
        send(reply);
        loop {
            // Looks at the state itself, so not while it is held.
            if over() || self.ended() || Instant::now() >= end {
                return Answer::Unanswered(Why::Timeout);
            }
            let state = self.state();
            if let Some(answer) = state.answer {
                return answer;
            }
            drop(self.bell.wait_timeout(state, NOTICE).unwrap_or_else(PoisonError::into_inner));
        }
    }
}

/// Something to send for a tool.
pub(crate) enum Reply {
    Done { waiting: Waiting, done: Done },
    Ask { waiting: Waiting, result: Value },
}

/// What a use of a tool has of the client that asked for it.
pub struct Chat<'a> {
    pub(crate) talk: &'a Talk,
    pub(crate) asks: bool,
    pub(crate) token: &'a (dyn Fn() -> String + Sync),
    pub(crate) send: &'a (dyn Fn(Reply) + Sync),
}

impl Chat<'_> {
    /// Whether the client says that it can put a question to the person alone. Any program can say so.
    pub fn says_it_asks(&self) -> bool {
        self.asks
    }

    /// Whether the client doesn't want the answer any more, or is gone.
    pub fn ended(&self) -> bool {
        self.talk.ended()
    }

    /// Puts a question to the person where the agent's chat is, and waits at most this long. Gives up as soon as `over`
    /// is true, or nobody wants the answer any more.
    pub fn ask(&self, question: &Question, most: Duration, over: &dyn Fn() -> bool) -> Answer {
        self.talk.ask(question, (self.token)(), most, over, self.send)
    }
}

impl std::fmt::Debug for Chat<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Chat")
    }
}
