//! What the person did, what their windows got, and what was seen meanwhile. All times are microseconds since 1970.
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

/// The number of the notes among the person's windows.
pub const THE_NOTES: usize = 2;

/// The name in front when no app is.
pub const NOBODY: &str = "nobody";

/// Something the person did, and which of their two windows it was meant for.
#[derive(Clone, Debug)]
pub struct Did {
    pub at: u64,
    pub desk: usize,
    pub what: String,
}

/// Something one of their windows was told.
#[derive(Clone, Debug)]
pub struct Got {
    pub at: u64,
    pub desk: usize,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    /// The app in front: one of the person's windows, or another app by name.
    Front(Result<usize, String>),
    /// An open menu that isn't the person's, by its app. It has the keyboard.
    Menu(Option<String>),
    /// A window over one of the person's, by its app. Clicks would land in it.
    Cover(Option<String>),
    /// The person's windows, front to back: 0 and 1 as elsewhere, and the notes.
    Order(Vec<usize>),
    Pointer(i32, i32),
    /// Someone wrote to the clipboard.
    Clipboard,
}

#[derive(Clone, Default, Debug)]
pub struct Story {
    pub began: u64,
    pub ended: u64,
    pub did: Vec<Did>,
    pub got: Vec<Got>,
    pub seen: Vec<(u64, Seen)>,
    /// Times without a look, from and to. What was seen at the end of one may have happened any time in it.
    pub blind: Vec<(u64, u64)>,
    /// When the person was moving the pointer.
    pub moving: Vec<(u64, u64)>,
    /// When they changed from one window to the other, and to which.
    pub switched: Vec<(u64, usize)>,
    /// What the agent was doing from when.
    pub steps: Vec<(u64, String)>,
}

impl Story {
    /// The earliest that something seen at a time can have happened.
    pub fn since(&self, at: u64) -> u64 {
        self.blind.iter().find(|(_, to)| *to == at).map_or(at, |(from, _)| *from)
    }

    /// The agent's step at a time.
    pub fn step(&self, at: u64) -> &str {
        self.steps.iter().rev().find(|(t, _)| *t <= at).map_or("before the first step", |(_, s)| s)
    }
}
