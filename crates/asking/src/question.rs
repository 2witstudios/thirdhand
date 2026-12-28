//! A question to the person that goes through the client, to where the agent's chat is, and a use of a tool that waits
//! for its answer.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::Done;
use crate::answer::{Answer, Why, Word, said};
use crate::plan::{plan_fits, texts_that_fit};
use crate::rpc::PERSON_ONLY;

/// How long to wait in a chat. PurePoint gives the person ten minutes; the rest is for its word to get here.
pub const IN_CHAT: Duration = Duration::from_secs(10 * 60 + 30);
/// How long a stop or a cancelled call can go unnoticed while a question is open.
const NOTICE: Duration = Duration::from_millis(50);
/// The one question in a request for input, and the one thing it asks for.
pub(crate) const KEY: &str = "allow";
/// The longest question that a chat takes, in characters.
pub const LONGEST_QUESTION: usize = 300;
/// That, and the longest app name.
const LONGEST: (usize, usize) = (LONGEST_QUESTION, 100);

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
    /// The lines of a card that shows a whole plan.
    plan: Vec<String>,
    /// What the person can unfold below lines of it, each with its line's number.
    texts: Vec<(usize, String)>,
}

impl Question {
    /// On one line, about this app, if any. The chat says itself who asks and on which machine. Nothing if it doesn't
    /// fit: nobody can agree to what they weren't shown. It offers a yes for this once.
    pub fn new(message: &str, app: &str) -> Option<Question> {
        let fits = message.chars().count() <= LONGEST.0;
        let (message, app) = (flat(message), flat(app));
        let (plan, texts) = (Vec::new(), Vec::new());
        fits.then_some(Question { message, app, job: false, always: false, rule: None, plan, texts })
    }

    /// About a whole plan: a card with these lines, one for each change, and one yes for all of them. Nothing if it
    /// doesn't fit. For [`Chat::ask_plan`] alone.
    pub fn plan(message: &str, app: &str, lines: &[String]) -> Option<Question> {
        let plan = lines.iter().map(|l| flat(l)).collect();
        Some(Question { plan, ..Question::new(message, app)? }).filter(|q| plan_fits(&q.plan))
    }

    /// Has the person unfold these below the lines of the plan with these numbers, counted from 1, as far as a card takes
    /// them. Somebody's whole texts, where the lines show only a part: a yes is to all of each, unfolded or not.
    #[must_use]
    pub fn unfolding(self, texts: &[(usize, String)]) -> Question {
        Question { texts: texts_that_fit(self.plan.len(), texts), ..self }
    }

    /// Offers a yes for all of this job as well.
    #[must_use]
    pub fn for_the_job(mut self) -> Question {
        self.job = true;
        self
    }

    /// Offers "always" and "never" as well, unless the app's name is one that couldn't be shown. Either makes this
    /// rule; whoever shows the question tells the person what it says, and keeps it. With a rule for a place alone the
    /// chat asks in its own words, and the message isn't sent.
    #[must_use]
    pub fn for_good(mut self, rule: Rule) -> Question {
        self.always = true;
        self.never(rule)
    }

    /// Offers "never" as well, and not "always". The rule is sent as it is, `exactly` too, and the message isn't sent for
    /// a place alone.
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
        if !self.plan.is_empty() {
            mark["plan"] = json!(self.plan);
        }
        if !self.texts.is_empty() {
            let texts = self.texts.iter().map(|(line, text)| json!({"line": line, "text": text}));
            mark["texts"] = texts.collect();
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

/// A request that waits for an answer.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub(crate) id: Value,
    pub(crate) modern: bool,
}

/// One use of a tool, from the first request to the answer, through as many requests as it takes.
pub(crate) struct Talk<C> {
    pub(crate) number: u64,
    state: Mutex<State<C>>,
    bell: Condvar,
}

struct State<C> {
    /// Whom to tell. Nobody while the client is asking its user.
    waiting: Option<Waiting>,
    /// The request that the open question went back to. Its client can still cancel it.
    asked: Option<Value>,
    /// What brings a new request back to it, once: every question has its own.
    token: Option<String>,
    /// What the open question offers, and what came back.
    offers: Vec<Word>,
    answer: Option<Answer>,
    /// Who brought it, until the tool takes them in.
    caller: Option<C>,
    /// Why what came back didn't count.
    refused: Option<String>,
    /// The answer to the tool, when nobody was there to be told.
    kept: Option<Done>,
    /// The client doesn't want it any more, or is gone.
    ended: bool,
}

impl<C> Talk<C> {
    pub(crate) fn new(number: u64, waiting: Waiting) -> Talk<C> {
        let state = State {
            waiting: Some(waiting),
            asked: None,
            token: None,
            offers: Vec::new(),
            answer: None,
            caller: None,
            refused: None,
            kept: None,
            ended: false,
        };
        Talk { number, state: Mutex::new(state), bell: Condvar::new() }
    }

    fn state(&self) -> MutexGuard<'_, State<C>> {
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

    /// Comes back with what the person said and by whom, and uses the token up. Gives the tool's answer, if it is
    /// done already. An error is why whoever brought it isn't listened to: then the person couldn't be asked.
    pub(crate) fn resume(&self, waiting: Waiting, responses: Result<(&Value, C), String>) -> Option<Reply> {
        let mut state = self.state();
        (state.token, state.asked) = (None, None);
        if let Some(done) = state.kept.take() {
            return Some(Reply::Done { waiting, done });
        }
        match responses {
            Ok((given, caller)) => {
                (state.answer, state.caller) = (Some(said(given, &state.offers)), Some(caller));
            }
            Err(why) => {
                (state.answer, state.refused) = (Some(Answer::Unanswered(Why::Nobody)), Some(why));
            }
        }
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
            if over() || self.ended() {
                return Answer::Unanswered(Why::Withdrawn);
            }
            if Instant::now() >= end {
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
pub struct Chat<'a, C = ()> {
    pub(crate) talk: &'a Talk<C>,
    pub(crate) asks: bool,
    pub(crate) plans: bool,
    pub(crate) token: &'a (dyn Fn() -> String + Sync),
    pub(crate) send: &'a (dyn Fn(Reply) + Sync),
}

impl<C> Chat<'_, C> {
    /// Whether the client says that it can put a question to the person alone. Any program can say so.
    pub fn says_it_asks(&self) -> bool {
        self.asks
    }

    /// Whether it says that it can show them a whole plan as well.
    pub fn says_it_shows_plans(&self) -> bool {
        self.plans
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

    /// Who brought the last answer, once. From then on they count, and nobody who came before.
    pub fn newest(&self) -> Option<C> {
        self.talk.state().caller.take()
    }

    /// The same with a plan. Nothing when the client can't show it: then nobody was asked, and it can be asked in
    /// another way.
    pub fn ask_plan(&self, plan: &Question, most: Duration, over: &dyn Fn() -> bool) -> Option<Answer> {
        // Whoever says so falsely gains nothing: the person is asked all the same.
        let answer = self.ask(plan, most, over);
        (!matches!(answer, Answer::Unanswered(Why::Plan | Why::Invalid))).then_some(answer)
    }
}

impl<C> std::fmt::Debug for Chat<'_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Chat")
    }
}
