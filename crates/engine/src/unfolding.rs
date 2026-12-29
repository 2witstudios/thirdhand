//! Lists of options that an app was asked to open. One that is closed before the app is known to have opened it may
//! open after that, so it isn't taken for closed.

use std::collections::BTreeMap;

use crate::hands::{Action, Answer, Ticket, Trouble};
use crate::view::{Control, Id, View};
use crate::watch::Heard;

#[derive(Debug, Default)]
pub(crate) struct Unfolding {
    /// The one that the app was asked to open last, until the step that did it has noted that.
    pub(crate) last: Option<Control>,
    /// Those not known to be open, and whether they were closed since.
    unknown: BTreeMap<Id, (Ticket, bool)>,
}

impl Unfolding {
    pub(crate) fn note(
        &mut self,
        action: &Action,
        ticket: Ticket,
        done: &Result<Answer, Trouble>,
        heard: &Heard,
    ) {
        match (action, done) {
            // One that gave no answer may still open it.
            (Action::Unfold(of), Ok(_) | Err(Trouble::Hung)) => {
                self.last = Some(of.clone());
                self.unknown.insert(of.id, (ticket, false));
                if matches!(done, Ok(Answer::Handled | Answer::Shown)) {
                    self.unknown.remove(&of.id);
                }
            }
            (Action::Fold(of), Ok(_)) => {
                self.unknown.retain(|id, (asked, _)| *id != of.id || !heard.handled(*asked));
                self.unknown.entry(of.id).and_modify(|(_, shut)| *shut = true);
            }
            _ => {}
        }
    }

    /// One whose options show is open.
    pub(crate) fn seen(&mut self, view: &View) {
        self.unknown.retain(|of, _| view.options(*of).next().is_none());
    }

    /// Whether it was closed too early to be sure that it stays closed.
    pub(crate) fn unsure(&self, of: Id) -> bool {
        self.unknown.get(&of).is_some_and(|(_, shut)| *shut)
    }
}
