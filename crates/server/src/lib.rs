//! What stands between agents and the engine, the same on every platform.
//!
//! An agent starts `thirdhand mcp`, which lives as long as the agent does and only passes lines on
//! ([`link`]). Behind it is one process that stays: a [`Host`] with the engine, the person's stop and
//! every agent's calls. The platform brings the bytes between the two, a window for questions
//! ([`Window`]) and the knowledge of who is calling ([`Who`]).
//!
//! No rules are here. What an agent may do is the engine's to say, and its answers are passed on as
//! they are.

mod host;
pub mod link;
mod mcp;
mod question;
mod rpc;
mod tools;

pub use host::{Host, Known, Peer, Served, Strangers, Who, Window};
pub use question::{IN_CHAT, PATIENCE, heading, words};
