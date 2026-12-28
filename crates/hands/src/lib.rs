//! What every platform looks like to the engine, a desktop that isn't real, and the tests both the fake
//! and the real ones have to pass.
//!
//! The interface itself is written in `engine::hands`, beside the guard, because its `act` takes a
//! permit that only the guard can make. A platform crate needs nothing but this crate.

pub mod contract;
pub mod fake;

pub use engine::chord::Chord;
pub use engine::guard::Permit;
pub use engine::hands::*;
pub use engine::place::{Page, Place, Site};
pub use engine::record::{Front, FrontRecord, SETTLES, STARTS, TOUCHED, WAKES, Who, Window};
pub use engine::rules::By;
pub use engine::view::*;
