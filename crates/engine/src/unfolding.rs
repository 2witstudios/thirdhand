//! Lists of options that an app was asked to open. One that is closed before the app is known to have opened it may
//! open after that, so it isn't taken for closed.

use std::collections::BTreeMap;

use crate::hands::{Action, Answer, Ticket, Trouble, What};
use crate::view::{Control, Id, View};
use crate::watch::Heard;

#[derive(Debug, Default)]
pub(crate) struct Unfolding {
    /// The one that the app was asked to open last, until the step that did it has noted that.
    pub(crate) last: Option<Control>,
    /// Those of which no options were seen, whether the app has said at once that it opened it, and whether it may be open
    /// though it was closed.
    unseen: BTreeMap<Id, (Ticket, bool, bool)>,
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
                // Only its own word says that it did. That it was asked without a mistake is none.
                self.unseen.insert(of.id, (ticket, matches!(done, Ok(Answer::Handled)), done.is_err()));
            }
            (Action::Fold(of), Ok(answer)) if *answer != Answer::Silent => {
                self.unseen.retain(|id, (asked, said, _)| {
                    *id != of.id || !(*said || heard.said(What::Handled(*asked)))
                });
            }
            _ => {}
        }
    }

    /// It is about to be closed, whatever comes of that.
    pub(crate) fn closes(&mut self, of: Id) {
        self.unseen.entry(of).and_modify(|(.., may)| *may = true);
    }

    /// One whose options show is open.
    pub(crate) fn seen(&mut self, view: &View) {
        self.unseen.retain(|of, _| view.options(*of).next().is_none());
    }

    /// Whether it may be open, though it was closed or nothing shows it.
    pub(crate) fn unsure(&self, of: Id) -> bool {
        self.unseen.get(&of).is_some_and(|(.., may)| *may)
    }
}
