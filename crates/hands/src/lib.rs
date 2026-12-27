//! What every platform looks like to the engine, and a desktop that isn't real.
//!
//! The interface itself is written in `engine::hands`, beside the guard, because its `act` takes a
//! permit that only the guard can make. A platform crate needs nothing but this crate.

pub mod fake;

pub use engine::chord::Chord;
pub use engine::guard::{Basis, Permit};
pub use engine::hands::*;
pub use engine::view::*;
