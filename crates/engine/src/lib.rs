//! Turns an agent's steps into actions, and what the app then shows into receipts.
//!
//! It knows no platform and no app by name; `rules` checks that. `docs/contract.md` says what the words
//! in an answer promise. The way through the code is the way of a step:
//!
//! 1. [`step`] reads what the agent wrote.
//! 2. `find` finds the control it means in a [`view`].
//! 3. [`guard`] judges what would happen, by [`risk`] and trust, and gives a permit or a no.
//! 4. `watch` spends the permit, the only place where something is done to an app.
//! 5. [`receipt`] says what the app was then seen to be, if anything.
//! 6. `report` puts it in words.

pub mod chord;
pub mod engine;
mod find;
mod front;
pub mod guard;
pub mod hands;
pub mod job;
mod letters;
mod lexicon;
mod looks;
mod meaning;
mod more;
pub mod receipt;
mod report;
pub mod risk;
mod run;
pub mod step;
mod steps;
mod text;
mod turns;
pub mod view;
pub mod watch;
mod words;

pub use engine::{Call, Engine, Limits, Outcome};
