//! Tables: which of their rows are read, and which are taken as they were.

use std::collections::HashMap;
use std::time::Duration;

use engine::hands::Moment;
use engine::view::{Control, Role};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

use crate::read::{Around, Node, Walk, bare, sort};
use crate::uia::Element;
use crate::{clock, quirks};

/// Of a very long table, this many rows.
const ROWS: usize = 300;

/// What the rows of each table held when all of them were last read, in order.
pub(crate) type Tables = HashMap<Vec<i32>, Vec<(Vec<i32>, Vec<Node>)>>;

/// For the rows a list keeps back, no longer than this. There may be a million, and each takes a
/// millisecond or two.
const PATIENCE: Duration = Duration::from_millis(900);

/// Kept for the rest of the window: half the rows in time are worth more than all of them too late.
const REST: Duration = Duration::from_millis(300);

/// How often a list that fails is asked from the start again.
const AGAIN: usize = 3;

/// The rows of each list that keeps some back, by the list's number, and whether these are all.
pub(crate) type Lists = HashMap<Vec<i32>, (Vec<Element>, bool)>;

/// Newer toolkits make a row only when it comes into view. Asked one by one, their lists do name the
/// others, from where the last look ran out of time. Nothing if this one can't be asked.
fn named(list: &Element, mut all: Vec<Element>, until: Moment) -> Option<(Vec<Element>, bool)> {
    let p = list.can::<IUIAutomationItemContainerPattern>(UIA_ItemContainerPatternId)?;
    let patience = || clock::now() + PATIENCE.min(clock::left(until).saturating_sub(REST));
    let mut end = patience();
    let mut last = all.last().cloned();
    let mut failed = 0;
    let (mut find, mut read) = (Duration::ZERO, Duration::ZERO);
    while !clock::left(end).is_zero() && all.len() < 4 * ROWS {
        // SAFETY: an ordinary call. No property means every item.
        let t0 = clock::now();
        let next = unsafe {
            p.FindItemByProperty(last.as_ref().map(|l| &l.0), UIA_PROPERTY_ID(0), &VARIANT::default())
        };
        let next = match next {
            Ok(next) => Element(next),
            // Nothing, and no error: that was the last one.
            Err(e) if e.code().is_ok() => { crate::clock::trace(&format!("rows all {} find {find:?} read {read:?}", all.len())); return Some((all, true)) }
            // Chrome's lists fail at once, every time. They have made all they show.
            Err(_) if last.is_none() && failed == 0 => return Some((all, true)),
            Err(_) if failed == AGAIN => break,
            Err(_) => {
                // The row it was asked to go on from can be gone while a list is being built.
                failed += 1;
                std::thread::park_timeout(quirks::UNANNOUNCED);
                (last, all) = (None, Vec::new());
                continue;
            }
        };
        if last.is_none() {
            // An app asked for the first time may take that long to begin.
            end = patience();
        }
        find += clock::now().since(t0); let t0 = clock::now();
        all.push(next.alone().unwrap_or_else(|_| next.clone()));
        read += clock::now().since(t0);
        last = Some(next);
    }
    crate::clock::trace(&format!("rows cut {} find {find:?} read {read:?}", all.len()));
    Some((all, false))
}

/// Puts the rows a list keeps back among those it has made. Gives all of them, as they are now. False if
/// there are more than were asked for.
fn kept_back(
    list: &Element,
    kids: &mut Vec<Element>,
    was: Option<(Vec<Element>, bool)>,
    until: Moment,
) -> (Vec<Element>, bool) {
    let found = match was {
        Some((all, complete)) if complete || all.len() >= 4 * ROWS => Some((all, complete)),
        was => named(list, was.map(|w| w.0).unwrap_or_default(), until),
    };
    let Some((all, mut complete)) = found else { return (Vec::new(), true) };
    let end = clock::now() + quirks::CLOSING;
    if all.len() <= kids.iter().filter(|k| is_row(k)).count() {
        return (all, complete);
    }
    let mut made: HashMap<Vec<i32>, Element> = HashMap::new();
    let mut rest = Vec::new();
    for kid in kids.drain(..) {
        if is_row(&kid) {
            made.insert(kid.number_in_system(), kid);
        } else {
            rest.push(kid);
        }
    }
    let mut rows = Vec::new();
    for item in all {
        // One that isn't made yet says no more than it did, and asking each takes a millisecond or two.
        let as_it_was = || item.unmade().then(|| item.clone());
        match made.remove(&item.number_in_system()).or_else(as_it_was).or_else(|| in_time(&item, end)) {
            Some(now) => rows.push(now),
            None => complete = false,
        }
    }
    rows.extend(made.into_values());
    kids.extend(rows.iter().cloned());
    kids.extend(rest);
    (rows, complete)
}

/// A row as it is now. While its list is being built it can't be asked for a moment.
fn in_time(item: &Element, end: Moment) -> Option<Element> {
    loop {
        match item.again() {
            Ok(now) => return Some(now),
            Err(_) if clock::left(end).is_zero() => return None,
            Err(_) => std::thread::park_timeout(quirks::UNANNOUNCED),
        }
    }
}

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
        let mut kids = e.kids();
        let mut all = true;
        if self.held.is_none() && e.yes(UIA_IsItemContainerPatternAvailablePropertyId) {
            let list = e.number_in_system();
            let was = self.lists.remove(&list);
            let (rows, complete) = kept_back(e, &mut kids, was, self.until);
            all = complete;
            self.cut |= !all;
            self.named.insert(list, (rows, complete));
        }
        if kids.len() <= ROWS {
            return kids;
        }
        let (rows, mut rest): (Vec<_>, Vec<_>) = kids.into_iter().partition(is_row);
        let first = rows.iter().position(|r| !r.yes(UIA_IsOffscreenPropertyId)).unwrap_or(0);
        if rows.len() > ROWS {
            self.cut = true;
            let to = (first + ROWS).min(rows.len());
            let more = if all { "" } else { "more than " };
            let value = format!("table of {more}{} rows; these are {} to {to}", rows.len(), first + 1);
            let control = Control { role: Role::Text, value, depth: inside.depth, ..Control::default() };
            let key = (e.number_in_system(), -1);
            self.nodes.push(Node { key, ..bare(e, control, inside.host) });
        }
        rest.extend(rows.into_iter().skip(if rest.is_empty() { first } else { 0 }).take(ROWS));
        rest
    }
}
