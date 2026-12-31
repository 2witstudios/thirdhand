//! Turns an agent's steps into actions, and what the app then shows into receipts.
//!
//! It knows no platform and no app by name; `rules` checks that. `docs/contract.md` says what the words
//! in an answer promise. The way through the code is the way of a step:
//!
//! 1. [`step`] reads what the agent wrote.
//! 2. `find` finds the control it means in a [`view`].
//! 3. `reach` works out everything it would touch; [`guard`] judges that, by [`risk`], what is `known` to do
//!    no harm, and by the one [`table`] of [`rules`]. It gives a permit, a question or a no.
//! 4. `watch` spends the permit, the only place where something is done to an app.
//! 5. [`receipt`] says what the app was then seen to be, if anything.
//! 6. `report` puts it in words.

mod again;
mod asking;
mod by_words;
mod choosing;
pub mod chord;
pub mod claims;
mod clicks;
mod clipboard;
mod close;
mod deed;
mod deeds;
mod done_on;
mod draft;
pub mod engine;
mod filled;
mod find;
mod first;
mod folders;
mod forbidden;
mod found;
pub mod front;
mod giving;
pub mod guard;
mod habit;
mod halt;
mod handing;
pub mod hands;
mod held;
mod in_layer;
mod instructs;
mod jobs;
mod known;
mod lacks;
pub mod landing;
mod later;
mod letters;
mod lexicon;
mod list;
mod money;
mod names;
mod opening;
mod own;
mod phrases;
pub mod place;
mod price;
mod question;
mod reach;
mod reason;
pub mod receipt;
pub mod record;
mod report;
pub mod risk;
pub mod rules;
mod run;
mod saving;
mod says;
mod seen;
mod sentences;
mod set;
mod shown;
pub mod step;
mod steps;
pub mod table;
mod text;
mod together;
mod told;
mod turns;
mod unfolding;
mod using;
pub mod view;
pub mod watch;
mod whole;
mod wire;
mod words;

pub use by_words::by_words;
pub use engine::{Call, Engine, Limits, Outcome};
pub use lacks::{COVERED, MINIMISED, MINIMISED_AND_OFF};
