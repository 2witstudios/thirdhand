//! A table's rows: those out of view are read last, as far as the time goes.

use std::collections::HashSet;

use engine::hands::Scope;
use engine::view::{Control, Role};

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
        let done = self.go(row, at);
        let held = std::mem::replace(&mut self.out, before);
        done?;
        let held: Vec<Control> = held.iter().filter_map(Part::told).cloned().collect();
        self.kept.rows.insert(row.clone(), held.clone());
        Ok(held)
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
                let was = self.kept.rows.get(row);
                if let Some(was) = was.filter(|_| self.scope == Scope::Visible) {
                    out.extend_from_slice(was);
                    continue;
                }
                if !late {
                    self.tree.ahead(row, false);
                    match self.row(row, &at) {
                        Err(Lost::Late) => late = true,
                        Err(lost) => return Err(lost),
                        Ok(held) => {
                            out.extend(held);
                            continue;
                        }
                    }
                }
                match self.kept.rows.get(row) {
                    Some(was) => {
                        old += 1;
                        out.extend_from_slice(was);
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
