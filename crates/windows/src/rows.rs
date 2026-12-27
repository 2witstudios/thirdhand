//! Tables: which of their rows are read, and which are taken as they were.

use std::collections::HashMap;

use hands::{Control, Role};
use windows::Win32::UI::Accessibility::*;

use crate::read::{Around, Node, Walk, bare, sort};
use crate::uia::Element;

/// Of a very long table, this many rows.
const ROWS: usize = 300;

/// What the rows of each table held when all of them were last read, in order.
pub(crate) type Tables = HashMap<Vec<i32>, Vec<(Vec<i32>, Vec<Node>)>>;

pub(crate) fn is_row(e: &Element) -> bool {
    [UIA_ListItemControlTypeId, UIA_DataItemControlTypeId, UIA_TreeItemControlTypeId].contains(&sort(e))
}

impl Walk {
    /// A table's rows. Those out of view are taken as they were if only what is in view was asked for.
    pub(crate) fn table(&mut self, table: Vec<i32>, kids: Vec<Element>, inside: &Around) {
        let (rows, rest): (Vec<_>, Vec<_>) = kids.into_iter().partition(is_row);
        rest.iter().for_each(|kid| self.go(kid, inside));
        let mut here: Vec<(Vec<i32>, Option<Element>)> =
            rows.into_iter().map(|r| (r.number_in_system(), Some(r))).collect();
        let was = self.held.as_mut().and_then(|h| h.remove(&table)).unwrap_or_default();
        let place: HashMap<Vec<i32>, usize> =
            here.iter().enumerate().map(|(i, (n, _))| (n.clone(), i)).collect();
        let mut now = Vec::new();
        for (row, held) in was {
            let there = place.get(&row).and_then(|i| here[*i].1.take());
            now.push(match there {
                Some(e) => (row, self.row(&e, inside)),
                None => {
                    let held = self.as_it_is(held, inside);
                    (row, held)
                }
            });
        }
        for (row, e) in here {
            if let Some(e) = e {
                now.push((row, self.row(&e, inside)));
            }
        }
        self.tables.insert(table, now);
    }

    /// A row out of view, as it was. One that is or was just selected is asked again: there are few of
    /// those, and it is what a step on a row changes.
    fn as_it_is(&mut self, held: Vec<Node>, inside: &Around) -> Vec<Node> {
        let used = held.first().filter(|n| n.control.selected || self.used.as_ref() == Some(&n.key));
        if let Some(now) = used.and_then(|n| n.element.again().ok()) {
            return self.row(&now, inside);
        }
        self.nodes.extend(held.iter().cloned());
        held
    }

    fn row(&mut self, e: &Element, inside: &Around) -> Vec<Node> {
        let from = self.nodes.len();
        self.go(e, inside);
        self.nodes[from..].to_vec()
    }

    /// What is inside. All rows of a table, not only those in view, but of a very long one a part.
    pub(crate) fn kids(&mut self, e: &Element, inside: &Around) -> Vec<Element> {
        let kids = e.kids();
        if kids.len() <= ROWS {
            return kids;
        }
        let (rows, mut rest): (Vec<_>, Vec<_>) = kids.into_iter().partition(is_row);
        let first = rows.iter().position(|r| !r.yes(UIA_IsOffscreenPropertyId)).unwrap_or(0);
        if rows.len() > ROWS {
            self.cut = true;
            let to = (first + ROWS).min(rows.len());
            let value = format!("table of {} rows; these are {} to {to}", rows.len(), first + 1);
            let control = Control { role: Role::Text, value, depth: inside.depth, ..Control::default() };
            let key = (e.number_in_system(), -1);
            self.nodes.push(Node { key, ..bare(e, control, inside.host) });
        }
        rest.extend(rows.into_iter().skip(if rest.is_empty() { first } else { 0 }).take(ROWS));
        rest
    }
}
