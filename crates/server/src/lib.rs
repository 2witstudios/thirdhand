//! What stands between agents and the engine, the same on every platform.
//!
//! An agent starts `thirdhand mcp`, which lives as long as the agent does and only passes lines on
//! ([`relay()`]). Behind it is one process that stays: a [`Host`] with the engine, the person's stop and
//! every agent's calls. The platform brings the bytes between the two, a window for questions
//! ([`Window`]) and the knowledge of who is calling ([`Who`]).
//!
//! No rules are here. What an agent may do is the engine's to say, and its answers are passed on as
//! they are.

mod host;
pub mod link;
mod question;
mod relay;
mod rests;
mod stop;
mod tools;
mod who;
mod work;

pub use host::{Host, Served, Window};
pub use question::{IN_CHAT, LONGEST, PATIENCE, heading, longer, words};
pub use relay::relay;
pub use who::{Known, Peer, Strangers, Who};
