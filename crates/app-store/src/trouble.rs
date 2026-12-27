//! Why something didn't happen, sorted by who can do something about it.

use std::fmt;

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Only the person can go on: an agreement, a key, a role.
    Person(String),
    /// Apple said no to this request.
    Refused(String),
    /// A write may or may not have arrived. Look before doing it again.
    Unknown(String),
    /// It couldn't be done, and nothing was changed by trying.
    Failed(String),
    /// Our own rule: something the brief doesn't cover.
    OutOfBounds(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Person(s) => write!(f, "Only the person can go on from here: {s}"),
            Trouble::Refused(s) => write!(f, "Apple refused it: {s}"),
            Trouble::Unknown(s) => write!(f, "Nobody knows whether this arrived: {s}"),
            Trouble::Failed(s) => write!(f, "{s}"),
            Trouble::OutOfBounds(s) => write!(f, "Not allowed by this tool: {s}"),
        }
    }
}

impl std::error::Error for Trouble {}
