//! A window as it was read, and as it is judged: which page a control belongs to can be another than the one it stands on.

use std::ops::Deref;

use crate::guard::Permit;
use crate::hands::Action;
use crate::place::Place;
use crate::reach::{Cursor, cursor};
use crate::view::{Id, View};

/// What the window showed. Read from the app, and from nowhere else.
#[derive(Clone, Debug)]
pub struct Seen {
    view: View,
    /// Where the platform has those that are judged by another place.
    read: Vec<(Id, Place)>,
}

impl Seen {
    pub(crate) fn of(read: View) -> Seen {
        let places: Vec<(Id, Place)> = if read.controls.iter().any(crate::view::Control::in_page) {
            read.controls.iter().map(|c| (c.id, c.place.clone())).collect()
        } else {
            Vec::new()
        };
        let view = read.settled();
        let other = |(id, place): &(Id, Place)| view.get(*id).is_some_and(|c| c.place != *place);
        let read = places.into_iter().filter(other).collect();
        Seen { view, read }
    }

    /// The cursor is where it was, if the app doesn't say.
    pub(crate) fn recall(&mut self, cursor: Option<Id>) {
        self.view.focus = self.view.focus.or(cursor);
    }

    /// Keys land on what has the cursor. One that was known stays: the platform sees if it is another by now.
    pub(crate) fn aim(&self, action: &mut Action) {
        if let Action::Keys(_, at @ None) = action {
            *at = if let Cursor::In(c) = cursor(&self.view) { Some(c) } else { None };
        }
    }

    /// The permit as the platform has to have it, which compares where a control is with what it finds there.
    pub(crate) fn as_read(&self, permit: &mut Permit) {
        for c in permit.controls() {
            if let Some((_, place)) = self.read.iter().find(|(id, _)| *id == c.id) {
                c.place.clone_from(place);
            }
        }
    }

    /// The same permit as it was judged.
    pub(crate) fn as_judged(&self, permit: &mut Permit) {
        for c in permit.controls() {
            if let Some(judged) = self.view.get(c.id) {
                c.place.clone_from(&judged.place);
            }
        }
    }
}

impl Deref for Seen {
    type Target = View;
    fn deref(&self) -> &View {
        &self.view
    }
}
