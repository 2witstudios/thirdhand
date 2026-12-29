//! A question to the person that goes through the client, to where the agent's chat is, and a use of a tool that waits
//! for its answer.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::Done;
use crate::answer::{Answer, Why, Word};
use crate::flat::flat;
use crate::plan::{plan_fits, texts_that_fit};
use crate::rests::{CHANGED, ID, Phase};
use crate::rpc::PERSON_ONLY;
use crate::tells::{News, Reply, Tells};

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
    /// Whether they saw another one here before.
    changed: bool,
}

impl Question {
    /// On one line, about this app, if any. The chat says itself who asks and on which machine. Nothing if it doesn't
    /// fit: nobody can agree to what they weren't shown. It offers a yes for this once.
    pub fn new(message: &str, app: &str) -> Option<Question> {
        let fits = message.chars().count() <= LONGEST.0;
        let (message, app) = (flat(message), flat(app));
        let (plan, texts) = (Vec::new(), Vec::new());
        let (job, always, changed) = (false, false, false);
        fits.then_some(Question { message, app, job, always, rule: None, plan, texts, changed })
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

    /// Tells the chat that the person saw another question here before this one rested.
    #[must_use]
    pub fn changed(self, changed: bool) -> Question {
        Question { changed, ..self }
    }

    fn offers(&self) -> Vec<Word> {
        let more = [(self.job, Word::Job), (self.always, Word::Always)];
        std::iter::once(Word::Once).chain(more.into_iter().filter(|w| w.0).map(|w| w.1)).collect()
    }

    /// As it is sent. Only the person can answer it. `id`: by what it is known, if it can rest.
    fn request(&self, id: Option<&str>) -> Value {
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
        let mut params = json!({"mode": "form", "message": message, "requestedSchema": schema,
            "_meta": {PERSON_ONLY: mark}});
        if let Some(id) = id {
            params["_meta"][ID] = json!(id);
        }
        if self.changed {
            params["_meta"][CHANGED] = json!(true);
        }
        json!({"method": "elicitation/create", "params": params})
    }
}

/// A request that waits for an answer.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub(crate) id: Value,
    pub(crate) modern: bool,
    /// By what its client knows news of it, if it wants any, and how often it had some.
    pub(crate) news: Option<News>,
}

/// One use of a tool, from the first request to the answer, through as many requests as it takes.
pub(crate) struct Talk<C> {
    pub(crate) number: u64,
    state: Mutex<State<C>>,
    pub(crate) bell: Condvar,
}

pub(crate) struct State<C> {
    /// Whom to tell. Nobody while the client is asking its user.
    pub(crate) waiting: Option<Waiting>,
    /// The request that the open question went back to. Its client can still cancel it.
    pub(crate) asked: Option<Value>,
    /// What brings a new request back to it, once: every question has its own.
    pub(crate) token: Option<String>,
    /// Those that were used, the latest last.
    pub(crate) past: Vec<String>,
    /// Whether its questions can rest, by what the open one is known then, where it is, and whether the person opens it.
    pub(crate) rests: bool,
    pub(crate) id: String,
    pub(crate) phase: Phase,
    pub(crate) opened: bool,
    /// What the open question offers, and what came back.
    pub(crate) offers: Vec<Word>,
    pub(crate) answer: Option<Answer>,
    /// Who brought it, until the tool takes them in.
    pub(crate) caller: Option<C>,
    /// Why what came back didn't count.
    pub(crate) refused: Option<String>,
    /// The answer to the tool, when nobody was there to be told.
    pub(crate) kept: Option<Done>,
    /// The client doesn't want it any more, or is gone.
    pub(crate) ended: bool,
}

impl<C> Talk<C> {
    pub(crate) fn new(number: u64, waiting: Waiting, rests: bool) -> Talk<C> {
        let state = State {
            waiting: Some(waiting),
            asked: None,
            token: None,
            past: Vec::new(),
            rests,
            id: String::new(),
            phase: Phase::Over,
            opened: false,
            offers: Vec::new(),
            answer: None,
            caller: None,
            refused: None,
            kept: None,
            ended: false,
        };
        Talk { number, state: Mutex::new(state), bell: Condvar::new() }
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State<C>> {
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

    /// Whether it is done and nobody was there to be told, though its question went out, or nobody wants it any more.
    pub(crate) fn kept(&self) -> bool {
        let state = self.state();
        state.kept.is_some() && (state.asked.is_some() || state.ended)
    }

    /// A reply is about to go out, which can have waited long for a client that didn't read. If the tool is done by now, that
    /// goes in place of its question, and nothing if nobody wants it any more.
    pub(crate) fn goes(&self, reply: Reply) -> Option<Reply> {
        let mut state = self.state();
        let Reply::Ask { waiting, result } = reply else { return Some(reply) };
        if state.ended {
            return None;
        }
        if let Some(done) = state.kept.take() {
            return Some(Reply::Done { waiting, done });
        }
        state.asked = Some(waiting.id.clone());
        Some(Reply::Ask { waiting, result })
    }

    /// The next news of the request that waits, if its client wants any.
    pub(crate) fn news(&self) -> Option<News> {
        let mut state = self.state();
        let (token, count) = state.waiting.as_mut()?.news.as_mut()?;
        *count += 1;
        Some((token.clone(), *count))
    }

    /// Whether that news is still any, or the request has had its answer.
    pub(crate) fn wants(&self, news: &News) -> bool {
        let state = self.state();
        !state.ended && state.waiting.as_ref().is_some_and(|w| w.news.as_ref() == Some(news))
    }

    /// Who brought the last answer, once.
    pub(crate) fn newest(&self) -> Option<C> {
        self.state().caller.take()
    }

    /// Puts a question to the person and waits. A `token` brings the answer back here, and `send` tells the client, without
    /// waiting for one that doesn't read. Once its time is up it rests, if it can.
    pub(crate) fn ask(
        &self,
        question: &Question,
        token: &dyn Fn() -> String,
        most: Duration,
        over: &dyn Fn() -> bool,
        send: &dyn Fn(Tells),
    ) -> Answer {
        let end = Instant::now() + most;
        // One that is stopped by now is never shown.
        if over() || self.ended() {
            return Answer::Unanswered(Why::Withdrawn);
        }
        let reply = {
            let mut state = self.state();
            let Some(waiting) = state.waiting.take() else { return Answer::Unanswered(Why::Nobody) };
            let (id, token) = (token(), token());
            let known = state.rests.then_some(&*id);
            let result = json!({"inputRequests": {KEY: question.request(known)}, "requestState": token});
            (state.id, state.token, state.answer) = (id, Some(token), None);
            (state.offers, state.phase) = (question.offers(), Phase::Open);
            Reply::Ask { waiting, result }
        };
        send(Tells::Asks(reply));
        loop {
            // Looks at the state itself, so not while it is held.
            let over = over() || self.ended();
            let mut state = self.state();
            if over {
                state.phase = Phase::Over;
                return Answer::Unanswered(Why::Withdrawn);
            }
            if let Some(answer) = state.answer.take() {
                return answer;
            }
            if Instant::now() >= end {
                state.phase = if state.rests { Phase::Rests } else { Phase::Over };
                return Answer::Unanswered(Why::Timeout);
            }
            drop(self.bell.wait_timeout(state, NOTICE).unwrap_or_else(PoisonError::into_inner));
        }
    }
}
