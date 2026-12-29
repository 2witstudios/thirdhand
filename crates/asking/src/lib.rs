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
mod plan;
mod question;
mod rests;
mod rpc;
mod serve;
mod tells;

pub use answer::{Answer, Why, Word};
pub use chat::Chat;
pub use flat::flat;
pub use lines::{line, say};
pub use plan::{plan_fits, texts_that_fit};
pub use question::{Button, IN_CHAT, LONGEST_QUESTION, Place, Question, Rule};
pub use rests::{Rested, Resting};
pub use serve::serve;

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

/// Why a client isn't asked in its chat, where nothing more is known.
const NOT_KNOWN: &str = "it can't tell that this client speaks for you";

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

    /// Why this client can't be asked in its chat, for a person to read. What takes longer than a second is told without this.
    fn why_elsewhere(&self) -> String {
        NOT_KNOWN.to_owned()
    }

    /// Whether a question that this caller doesn't answer in its time can rest, by [`Chat::rest`]. Looked at again when
    /// it is to be opened.
    fn rests(&self, _caller: &Self::Caller) -> bool {
        false
    }

    /// Carries out a tool, on a thread of its own. It has to end soon after [`Chat::ended`]. If it
    /// panics, the agent hears that it failed.
    fn run(&self, what: &Self::Use, caller: Self::Caller, chat: &Chat<'_, Self::Caller>) -> Done;
}

/// The answer to a tool.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Done {
    /// For the agent.
    pub text: String,
    /// Whether it failed.
    pub failed: bool,
    /// For a client that sent rules: how often each of them counted.
    pub used: Option<BTreeMap<String, u64>>,
    /// Why there was nothing to ask any more when the person opened a question that rested, in one word.
    pub over: Option<&'static str>,
}
