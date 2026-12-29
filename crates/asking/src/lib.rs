//! Serves a program's tools to an agent over MCP, and lets a tool ask the person something in the middle: its request
//! ends with the question, and the answer comes with a new one. The work waits in between.
//!
//! What a tool does, what the question says and which answers it offers are the [`Program`]'s. So is whom to believe:
//! any client can say that it asks its person ([`Chat::says_it_asks`]), and only the program can know whether that is
//! so. What is sent and what counts as an answer is PurePoint's contract. `docs/questions.md` tells it for
//! a yes that counts once; the rest is in contract C5, "Permissions — thirdhand".

mod answer;
mod chat;
mod flat;
mod lines;
mod phones;
mod plan;
mod question;
mod rpc;
mod rule;
mod serve;
mod signed;
mod tells;

pub use answer::{Answer, Why, Word};
pub use chat::Chat;
pub use flat::flat;
pub use lines::{line, say};
pub use phones::{Phones, Stops};
pub use plan::{plan_fits, texts_that_fit};
pub use question::{IN_CHAT, LONGEST_QUESTION, Question};
pub use rule::{Button, Place, Rule};
pub use serve::serve;
pub use signed::{Crypto, Key, OPEN, Signed, Told};

use std::collections::BTreeMap;

use serde_json::Value;

/// What a client learns about a program.
#[derive(Clone, Debug)]
pub struct About {
    /// Its name for programs.
    pub name: &'static str,
    /// Its name for people.
    pub title: &'static str,
    /// Its version.
    pub version: &'static str,
    /// What an agent reads before it uses it.
    pub instructions: &'static str,
    /// The tools, as `tools/list` gives them.
    pub tools: Value,
    /// The extensions of the protocol that it names: an object.
    pub extensions: Value,
}

/// A program with tools.
pub trait Program: Sync {
    /// A tool with what it was given. Only the same use can be gone on with after a question.
    type Use: PartialEq + Send + Sync;
    /// Who calls, as far as the program knows.
    type Caller: Send;

    /// What clients are told.
    fn about(&self) -> About;

    /// Reads the use of a tool. Nothing if there is no such tool. An error is one for the agent to put right.
    fn read(&self, tool: &str, given: &Value) -> Option<Result<Self::Use, String>>;

    /// Who calls. `says` is what the client calls itself, and `given` what it says of the agent and its rules
    /// (`dev.purepoint/caller`). Neither proves anything. It is asked with every request to use a tool, also one that
    /// brings an answer. An error is why nothing is done for it, and what the agent hears.
    fn caller(&self, says: &str, given: Option<&Value>) -> Result<Self::Caller, String>;

    /// Why this client can't be asked in its chat, for a person to read. It may take a while to find out.
    fn why_elsewhere(&self) -> String {
        "it can't tell that this client speaks for you".to_owned()
    }

    /// What answers this method, which isn't one of the protocol's, on a thread of its own. Nothing if there is none.
    fn own(&self, _method: &str) -> Option<Own<'_>> {
        None
    }

    /// Carries out a tool, on a thread of its own. It has to end soon after [`Chat::ended`]. If it
    /// panics, the agent hears that it failed.
    fn run(&self, what: &Self::Use, caller: Self::Caller, chat: &Chat<'_, Self::Caller>) -> Done;
}

/// Answers one of the program's own methods, given its `params` and a way to know that the client is gone.
pub type Own<'a> = Box<dyn FnOnce(&Value, &dyn Fn() -> bool) -> Value + Send + 'a>;

/// The answer to a tool.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Done {
    /// For the agent.
    pub text: String,
    /// Whether it failed.
    pub failed: bool,
    /// For a client that sent rules: how often each of them counted.
    pub used: Option<BTreeMap<String, u64>>,
}
