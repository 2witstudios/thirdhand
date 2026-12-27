//! What is kept of an app between reads: the number of each control, and what a table's rows held.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use engine::view::{Control, Id};

/// What a part of a row says.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Said {
    /// Whose words these are: a button's, if they stand in one.
    pub(super) of: Id,
    /// Its name and its value. Nothing if it couldn't say.
    pub(super) words: Option<(String, String)>,
}

/// What a step of ours did to a control, by which its row says something else and is still the same row.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Ours {
    /// It was pressed, and may be called something else by that.
    Pressed(Id),
    /// It has these words from us.
    Wrote(Id, String),
}

impl Ours {
    fn excuses(&self, was: &Said, now: &Said) -> bool {
        let (Some(before), Some(after)) = (&was.words, &now.words) else { return false };
        was.of == now.of
            && match self {
                Ours::Pressed(id) => *id == now.of,
                Ours::Wrote(id, text) => *id == now.of && before.0 == after.0 && after.1 == *text,
            }
    }
}

/// What a row held when it was last read.
pub(super) struct Held {
    pub(super) controls: Vec<Control>,
    words: Vec<Said>,
    /// Since which reading it says that. A row can be used again for something else.
    age: u64,
}

pub(crate) struct Kept<E> {
    ids: HashMap<(E, bool), Id>,
    els: HashMap<Id, (E, bool)>,
    /// The row each of these stood in when it was told, and that row's age.
    stands: HashMap<Id, (E, u64)>,
    pub(super) rows: HashMap<E, Held>,
    /// Windows that were small when they were last read, with no rows out of view.
    pub(super) small: HashSet<E>,
    /// The control whose options were asked for. Apps go on listing them after they are closed.
    pub(crate) unfolded: Option<Id>,
    /// Its options as they were while it was open. AppKit's lists say of nothing inside them once they are shut, but the
    /// options themselves go on answering, and can be pressed.
    pub(crate) held: Vec<E>,
    /// What the last step did, until a read has seen what came of it or the next step begins.
    pub(crate) ours: Option<Ours>,
}

/// Counts for the whole process, so that no number is ever used for a second thing, not even in another app.
fn next() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Relaxed)
}

impl<E: Clone + Eq + Hash> Kept<E> {
    pub(crate) fn new() -> Self {
        Kept {
            ids: HashMap::new(),
            els: HashMap::new(),
            stands: HashMap::new(),
            rows: HashMap::new(),
            small: HashSet::new(),
            unfolded: None,
            held: Vec::new(),
            ours: None,
        }
    }

    /// Its number, for as long as it lives and stands where it did. `note` is for what we say about it ourselves.
    pub(crate) fn id(&mut self, el: &E, note: bool) -> Id {
        let els = &mut self.els;
        *self.ids.entry((el.clone(), note)).or_insert_with_key(|key| {
            let id = Id(next());
            els.insert(id, key.clone());
            id
        })
    }

    /// What has this number.
    pub(crate) fn el(&self, id: Id) -> Option<E> {
        self.els.get(&id).filter(|(_, note)| !note).map(|(el, _)| el.clone())
    }

    /// The window that will probably be asked about in one question at the next read, if it is only one.
    pub(crate) fn next(&self) -> Option<E> {
        let mut small = self.small.iter();
        small.next().filter(|_| small.next().is_none()).cloned()
    }

    /// Whether what a row held is still to be told: a part of it may have been found in another row since.
    pub(super) fn whole(&self, held: &Held) -> bool {
        held.controls.iter().all(|c| self.els.contains_key(&c.id))
    }

    /// Whether this was told as something in a table's row.
    pub(crate) fn in_row(&self, id: Id) -> bool {
        self.stands.contains_key(&id)
    }

    /// Keeps what a row holds now. Apps use a row's parts again for other rows: AppKit does as a table is scrolled. So
    /// a control that stood in another row, or in this one while that said something else, gets a new number, and
    /// whoever has the old one finds nothing.
    pub(super) fn keep(&mut self, row: &E, mut controls: Vec<Control>, mut words: Vec<Said>) -> Vec<Control> {
        let mut excused = false;
        let mut same = |(was, now): (&Said, &Said)| {
            let ours = was.words != now.words && self.ours.as_ref().is_some_and(|o| o.excuses(was, now));
            excused |= ours;
            now.words.is_some() && (was.words == now.words || ours)
        };
        let was = self.rows.get(row);
        let alike =
            |was: &&Held| was.words.len() == words.len() && was.words.iter().zip(&words).all(&mut same);
        let age = was.filter(alike).map_or_else(next, |was| was.age);
        if excused {
            self.ours = None;
        }
        let here = (row.clone(), age);
        let mut anew = HashMap::new();
        for c in &controls {
            let Some(el) = self.el(c.id) else { continue };
            let mut id = c.id;
            if self.stands.get(&id).is_some_and(|stood| *stood != here) {
                self.forget(id);
                self.ids.remove(&(el.clone(), false));
                id = self.id(&el, false);
                anew.insert(c.id, id);
            }
            self.stands.insert(id, here.clone());
        }
        let now = |id: &mut Id| *id = anew.get(id).copied().unwrap_or(*id);
        controls.iter_mut().for_each(|c| {
            now(&mut c.id);
            c.of.iter_mut().for_each(now);
        });
        words.iter_mut().for_each(|w| now(&mut w.of));
        self.unfolded.iter_mut().for_each(now);
        self.rows.insert(row.clone(), Held { controls: controls.clone(), words, age });
        controls
    }

    fn forget(&mut self, id: Id) {
        self.els.remove(&id);
        self.stands.remove(&id);
    }

    /// Forgets what wasn't in the last read, once that is more than twice what was: apps make and drop
    /// things all day.
    pub(super) fn tidy(&mut self, controls: &[Control], rows: &HashSet<E>) {
        self.rows.retain(|row, _| rows.contains(row));
        if self.ids.len() > 2 * controls.len() + 1000 {
            let there: HashSet<Id> = controls.iter().map(|c| c.id).collect();
            self.ids.retain(|_, id| there.contains(id));
            self.els.retain(|id, _| there.contains(id));
            self.stands.retain(|id, _| there.contains(id));
        }
    }

    #[cfg(test)]
    pub(super) fn known(&self) -> usize {
        self.ids.len()
    }
}
