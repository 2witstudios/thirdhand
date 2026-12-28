//! What was done in the made-up apps, and what they showed.

use std::collections::HashMap;

use super::app::Known;
use crate::{Action, By, Control, File, Id, Moment, Ticket};

/// Something that was done to an app, by whose leave.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub struct Entry {
    /// When it was asked for, and when it was done.
    pub asked: Moment,
    pub at: Moment,
    pub run: u64,
    pub ticket: Ticket,
    pub agent: u64,
    pub by: Vec<By>,
    pub action: Action,
    /// What really had the cursor then, and whether the app said so.
    pub cursor: Option<Id>,
    pub said: bool,
}

/// What an app showed and what it knew at a time when it was read.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub struct Snapshot {
    pub at: Moment,
    pub run: u64,
    pub controls: Vec<Control>,
    pub knows: HashMap<Id, Known>,
    /// What really has the cursor, and whether the app said so.
    pub focus: Option<Id>,
    pub said: bool,
    pub files: Vec<File>,
    pub loading: bool,
}
