//! Who asks for what these tests do. What an agent may do in a window depends on what it did there before, so it has to be the same
//! one from step to step.

use engine::rules::{Caller, Level, Whose};

/// Someone who may do everything, the same one for the same number.
pub(crate) fn agent(n: u64) -> Caller {
    Caller { agent: Some(Whose::Connection(n)), ..Caller::at(Level::Full) }
}
