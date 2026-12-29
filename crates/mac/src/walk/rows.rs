//! A table's rows: those out of view are read last, as far as the time goes.

use std::collections::HashSet;

use engine::hands::Scope;
use engine::view::{Control, Role};

use super::kept::{Held, Said};
use super::told::slow;
use super::{Facts, Part, Rows, Spot, Tree, Walk};
use crate::ax::Lost;

/// The most rows of one table.
const ROWS: usize = 300;

impl<T: Tree> Walk<'_, T> {
    /// Puts off a row that is out of view.
    pub(super) fn later(&mut self, row: &T::El, at: &Spot) {
        match self.out.last_mut() {
            Some(Part::Later(rows, _)) => rows.push(row.clone()),
            _ => self.out.push(Part::Later(vec![row.clone()], at.clone())),
        }
    }

    /// What a row holds, which is kept too.
    pub(super) fn row(&mut self, row: &T::El, at: &Spot) -> Result<Vec<Control>, Lost> {
        let before = std::mem::take(&mut self.out);
        (self.words, self.silent, self.named) = (Vec::new(), Vec::new(), false);
        let done = self.go(row, at);
        let held = std::mem::replace(&mut self.out, before);
        done?;
        let held: Vec<Control> = held.iter().filter_map(Part::told).cloned().collect();
        let mut words = std::mem::take(&mut self.words);
        // Its picture may never say what it is called. Which file it is says whose row it is, if no other row is of that file.
        let mut silent = words
            .iter_mut()
            .filter(|w| w.words.is_none() && !at.place.is_page() && self.silent.contains(&w.of))
            .peekable();
        if silent.peek().is_some()
            && let Some(file) = self.tree.file(row)
            && self.kept.only(row, &file)
        {
            silent.for_each(|w| w.words = Some((String::new(), file.clone())));
        }
        if !self.named {
            // Nothing in it says whose row it is but what its buttons and fields are called, which may be the same in all.
            let place = self.tree.place(row).map(|n| (String::new(), n.to_string()));
            words.push(Said { of: self.kept.id(row, false), words: place });
        }
        Ok(self.kept.keep(row, held, words))
    }

    /// Notes what this says, by which a row is told from another. Whether something is ticked or chosen changes as it is
    /// used, and options come and go; the row stays the same.
    pub(super) fn says(&mut self, c: &Control, at: &Spot, unread: bool) {
        if c.of.is_some() {
            return;
        }
        let of = at.button.unwrap_or(c.id);
        let states = c.role.acts() && !c.role.writes() && c.role != Role::Link;
        let names = !c.role.acts() || matches!(c.role, Role::Link | Role::Image | Role::Row);
        let value = if states { "" } else { &c.value };
        if unread {
            self.words.push(Said { of, words: None });
        } else if !(c.secure || c.label.is_empty() && value.is_empty()) {
            self.named |= names && at.button.is_none() && c.role != Role::Button;
            self.words.push(Said { of, words: Some((c.label.clone(), value.to_owned())) });
        }
    }

    /// What a row that was put off held in an earlier read, where that is told instead of reading it again.
    fn as_before(&self, row: &T::El) -> Option<&Held> {
        let was = self.kept.rows.get(row).filter(|was| self.kept.whole(was));
        was.filter(|_| self.scope == Scope::Visible)
    }

    /// Has each of the app's windows and dialogs say what sort it is, if rows that were put off are to be read.
    pub(super) fn meet(&self) -> Result<(), Lost> {
        let unread = |row: &T::El| self.as_before(row).is_none();
        if !self.out.iter().any(|p| matches!(p, Part::Later(rows, _) if rows.iter().any(unread))) {
            return Ok(());
        }
        let is = |c: &&Control| matches!(c.role, Role::Window | Role::Dialog) && !c.in_page();
        let all = self.out.iter().filter_map(Part::told).filter(is);
        all.filter_map(|c| self.kept.el(c.id)).try_for_each(|el| self.tree.met(&el))
    }

    /// Reads what was put off, as far as the time goes. Says too whether that was too short.
    pub(super) fn fill(&mut self) -> Result<(Vec<Control>, bool), Lost> {
        let (mut out, mut late) = (Vec::new(), false);
        for part in std::mem::take(&mut self.out) {
            let (rows, at) = match part {
                Part::Told(c) => {
                    out.push(c);
                    continue;
                }
                Part::Later(rows, at) => (rows, at),
            };
            let (mut old, mut missing) = (0, 0);
            for row in &rows {
                if let Some(was) = self.as_before(row) {
                    out.extend_from_slice(&was.controls);
                    continue;
                }
                if !late {
                    self.tree.ahead(row, false);
                    match self.row(row, &at) {
                        Err(Lost::Late) => {
                            crate::clock::trace("LATE in the rows out of view");
                            late = true;
                        }
                        Err(lost) => return Err(lost),
                        Ok(held) => {
                            out.extend(held);
                            continue;
                        }
                    }
                }
                match self.kept.rows.get(row).filter(|was| self.kept.whole(was)) {
                    Some(was) => {
                        old += 1;
                        out.extend_from_slice(&was.controls);
                    }
                    None => missing += 1,
                }
            }
            if old + missing > 0 {
                out.push(Control {
                    id: self.kept.id(&rows[0], true),
                    role: Role::Text,
                    value: slow(old, missing),
                    place: at.place.clone(),
                    depth: at.told,
                    ..Control::default()
                });
            }
        }
        Ok((out, late))
    }

    /// Takes a table's rows for its children, those out of view included: paging through a list costs an
    /// agent a turn a page. Gives those in view.
    pub(super) fn rows(
        &mut self,
        el: &T::El,
        f: &mut Facts<T::El>,
        at: &Spot,
    ) -> Result<Option<HashSet<T::El>>, Lost> {
        let Rows { all: rows, in_view: view } = match self.tree.rows(el) {
            Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost),
            // One that has no rows to tell is read like anything else.
            Err(_) => return Ok(None),
            Ok(rows) if rows.all.is_empty() => return Ok(None),
            Ok(rows) => rows,
        };
        let all = rows.len();
        f.children = rows;
        if all > ROWS {
            let from = view.first().and_then(|v| f.children.iter().position(|r| r == v)).unwrap_or(0);
            let to = (from + ROWS).min(all);
            f.children = f.children[from..to].to_vec();
            self.out.push(Part::Told(Control {
                id: self.kept.id(el, true),
                role: Role::Text,
                value: format!("table of {all} rows; these are {} to {to}", from + 1),
                place: at.place.clone(),
                depth: at.told,
                ..Control::default()
            }));
        }
        self.rows.extend(f.children.iter().cloned());
        Ok(Some(view.into_iter().collect()))
    }
}
