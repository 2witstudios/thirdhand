//! Whose list it is, where an app shows a pop-up's options somewhere else: in a window of its own, or further down the
//! page. A list is a pop-up's if the page says so, or if it can only have come from opening that very pop-up. Once
//! known it stays that one. In all other cases the pop-up has no options: a wrong guess would choose in another control.

use std::collections::HashSet;

use engine::view::Role;

use crate::read::{Key, Node};

/// A pop-up that was opened here.
struct Opened {
    popup: Key,
    /// The rows there were before, the lists they were in, and the lists of others.
    before: HashSet<Key>,
    /// Its list, once that is known. One whose options are inside it has itself here.
    list: Option<Key>,
    /// Nothing was done since it was opened, and no other one was waiting for its list. Then a new one is its.
    alone: bool,
    /// Whether it says that it is open. Nothing if it never did.
    open: Option<bool>,
    /// What the person did in its app after that can have brought a list; in the system's milliseconds.
    since: u64,
}

#[derive(Default)]
pub(crate) struct Popups(Vec<Opened>);

impl Popups {
    /// A pop-up is about to be opened. These rows are there, each with the list it is in.
    pub(crate) fn opens<'a>(
        &mut self,
        popup: &Key,
        rows: impl Iterator<Item = (&'a Key, Option<&'a Key>)>,
        since: u64,
    ) {
        let old = self.0.iter().position(|o| o.popup == *popup).and_then(|i| self.0.remove(i).list);
        let rows: Vec<_> = rows.collect();
        // One that has closed is over, and so is one whose list has gone, whatever it says: the same list can be used
        // for another. One that never said it is open can still get its list.
        let there = |o: &Opened| o.list.is_none() || o.list.as_ref() == Some(&o.popup) || o.shows(&rows);
        self.0.retain(|o| o.open != Some(false) && there(o));
        let mut before: HashSet<Key> = self.0.iter().filter_map(|o| o.list.clone()).collect();
        for (row, list) in rows.iter().filter(|(_, list)| list.is_none() || *list != old.as_ref()) {
            before.extend([*row].into_iter().chain(*list).cloned());
        }
        let alone = !self.0.iter().any(Opened::waits);
        self.0.push(Opened { popup: popup.clone(), before, list: None, alone, open: None, since });
    }

    /// Something is done to this control. A list that comes after that can come from that.
    pub(crate) fn done_to(&mut self, control: Option<&Key>) {
        self.0.iter_mut().filter(|o| Some(&o.popup) != control).for_each(|o| o.alone = false);
    }

    /// The person may have done something in this app since then: a list that comes after that can be theirs.
    pub(crate) fn person(&mut self, used_since: impl Fn(u64) -> bool) {
        self.0.iter_mut().filter(|o| o.alone && used_since(o.since)).for_each(|o| o.alone = false);
    }

    /// Whether nobody could tell a list of this one from another's.
    pub(crate) fn unsure(&self, popup: &Key) -> bool {
        self.0.iter().any(|o| o.popup == *popup && o.waits() && !o.alone)
    }

    /// Those that were opened here and wait for their lists. They are about to be closed, and none is waited for any
    /// more. What the person opened isn't among them.
    pub(crate) fn give_up(&mut self) -> Vec<Key> {
        self.0.retain(|o| o.open.is_some());
        self.0.iter().filter(|o| o.waits()).map(|o| o.popup.clone()).collect()
    }

    /// Makes the rows of each open pop-up's list its options.
    pub(crate) fn adopt(&mut self, nodes: &mut [Node]) {
        for o in &mut self.0 {
            let Some(popup) = nodes.iter().find(|n| n.key == o.popup) else { continue };
            if nodes.iter().any(|n| popup.open && n.of.as_ref() == Some(&o.popup)) {
                o.list = Some(o.popup.clone());
            }
            {
                use std::io::Write as _;
                let line = format!("SEEN {:?} role {:?} open {} o.open {:?} alone {} list {:?} lists {:?} rows {:?}\n", popup.control.label, popup.control.role, popup.open, o.open, o.alone, o.list, popup.element.lists(),
                    nodes.iter().filter(|n| matches!(n.control.role, Role::Row | Role::Option)).map(|n| (n.control.label.clone(), n.control.role, n.list.clone())).collect::<Vec<_>>());
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("why.txt")) { let _ = f.write_all(line.as_bytes()); }
            }
            let rows = nodes.iter().filter(|n| n.control.role == Role::Row);
            let rows: Vec<_> = rows.map(|n| (&n.key, n.list.as_ref())).collect();
            let list = o.its(popup.open, &rows, || {
                // On every control Chrome also names the list that is open in the browser's own window.
                let here = |l: &Key| {
                    let mut of = nodes.iter().filter(|n| n.list.as_ref() == Some(l));
                    of.any(|n| n.control.in_page() == popup.control.in_page())
                };
                popup.element.lists().into_iter().find(here)
            });
            for n in
                nodes.iter_mut().filter(|n| list.is_some() && n.list == list && n.control.role == Role::Row)
            {
                n.control.role = Role::Option;
                n.of = Some(o.popup.clone());
            }
        }
    }
}

impl Opened {
    /// Whether its list is still to come. Once it has closed without one that is over, and if it is open again the person
    /// has opened it.
    fn waits(&self) -> bool {
        self.list.is_none() && self.open != Some(false)
    }

    fn shows(&self, rows: &[(&Key, Option<&Key>)]) -> bool {
        self.list.is_some() && rows.iter().any(|r| r.1 == self.list.as_ref())
    }

    /// The list that shows its options, if there is one now. `linked` is the one the page says is its.
    fn its(
        &mut self,
        open: bool,
        rows: &[(&Key, Option<&Key>)],
        linked: impl FnOnce() -> Option<Key>,
    ) -> Option<Key> {
        let over = self.list.is_none() && self.open == Some(false);
        if !open || over {
            self.open = self.open.map(|_| false);
            return None;
        }
        self.open = Some(true);
        if rows.is_empty() || self.shows(rows) {
            return self.list.clone();
        }
        if let Some(linked) = linked() {
            self.list = Some(linked);
        } else if self.list.is_none() && self.alone {
            let old = |key: &Key| self.before.contains(key);
            let mut new = rows.iter().filter(|r| !old(r.0) && !r.1.is_some_and(old)).map(|r| r.1);
            let first = new.next().flatten();
            self.list = first.filter(|f| new.all(|l| l == Some(*f))).cloned();
        }
        self.list.clone()
    }
}

#[cfg(test)]
#[path = "../tests/unit/popups.rs"]
mod tests;
