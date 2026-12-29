//! What a use of a tool has of the client that asked for it.

use std::time::Duration;

use crate::answer::{Answer, Why};
use crate::phones::Phones;
use crate::question::{Question, Talk};
use crate::signed::Crypto;
use crate::tells::{News, Tells};

/// What a use of a tool has of the client that asked for it.
pub struct Chat<'a, C = ()> {
    pub(crate) talk: &'a Talk<C>,
    pub(crate) asks: bool,
    pub(crate) plans: bool,
    pub(crate) signs: bool,
    pub(crate) token: &'a (dyn Fn() -> String + Sync),
    pub(crate) send: &'a (dyn Fn(Tells) + Sync),
    pub(crate) tell: &'a (dyn Fn(News, Option<&'static str>, Duration) + Sync),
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

    /// Whether it says that it can take a question to the person's phones.
    pub fn says_it_reaches_phones(&self) -> bool {
        self.signs
    }

    /// Whether the client doesn't want the answer any more, or is gone.
    pub fn ended(&self) -> bool {
        self.talk.ended()
    }

    /// Puts a question to the person where the agent's chat is, and waits at most this long. Gives up as soon as `over`
    /// is true, or nobody wants the answer any more.
    pub fn ask(&self, question: &Question, most: Duration, over: &dyn Fn() -> bool) -> Answer {
        self.talk.ask(question, self.token, most, over, self.send)
    }

    /// Puts a question to the person's phones, while it stands in the program's own window as well. A yes has the person's
    /// signature or comes from that window.
    pub fn ask_phones(&self, phones: &Phones<'_>, crypto: &impl Crypto) -> Answer {
        self.talk.ask_phones(phones, crypto, self.token, self.send)
    }

    /// Tells the client at once that the person is asked in the program's own window for so long, and why not in its chat.
    /// Only one is told that says it can ask them, and that wants news of this call. Without a `why` it is
    /// [`why_elsewhere`](crate::Program::why_elsewhere). A client that doesn't read holds nothing up.
    pub fn asks_elsewhere(&self, why: Option<&'static str>, most: Duration) {
        if let Some(news) = self.asks.then(|| self.talk.news()).flatten() {
            (self.tell)(news, why, most);
        }
    }

    /// Who brought the last answer, once. From then on they count, and nobody who came before.
    pub fn newest(&self) -> Option<C> {
        self.talk.newest()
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
