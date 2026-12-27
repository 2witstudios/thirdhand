//! Menu bars that apps draw themselves. Nobody knows what is in a menu there until it has been opened, so
//! it is opened from behind, read, and closed again.

use std::collections::HashSet;

use hands::{Answer, Chord, Menu, MenuItem, Moment, Role};
use windows::Win32::UI::Accessibility::*;

use crate::act::{Way, by};
use crate::desk::Win;
use crate::read::{Key, Node, Walk};
use crate::rows::{Lists, Tables};
use crate::session::walk;
use crate::{No, clock, ears, menus};

/// Only what is in view, which menus are. Asking long lists for all their rows would take the time.
fn look(windows: Vec<Win>, until: Moment) -> Result<Walk, No> {
    walk(windows, Some(Tables::new()), None, Lists::new(), until)
}

fn items(walk: Walk) -> Vec<Node> {
    walk.nodes.into_iter().filter(|n| n.control.role == Role::MenuItem).collect()
}

/// The menus that were opened on the way to one, closed again when this goes, the last first. It is
/// waited for only until then; an app that hangs closes them when it comes to it.
struct Opened(Vec<Node>, Moment);

impl Opened {
    /// The item was chosen, and that closes them.
    fn done(mut self) {
        self.0.clear();
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        for menu in self.0.drain(..).rev() {
            let _ = by(&menu, &[Way::Collapse], self.1);
        }
    }
}

fn leads(node: &Node) -> bool {
    node.element
        .can::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
        // SAFETY: an ordinary call. An item that never opens says so.
        .and_then(|p| unsafe { p.CurrentExpandCollapseState() }.ok())
        .is_some_and(|s| s != ExpandCollapseState_LeafNode)
}

/// What is in the menu under this path, with the menus that had to be opened for it.
fn under(
    pid: u32,
    windows: &dyn Fn() -> Vec<Win>,
    path: &[String],
    until: Moment,
) -> Result<(Vec<Node>, Opened), No> {
    let mut opened = Opened(Vec::new(), until);
    let mut level = items(look(windows(), until)?);
    let mut before: HashSet<Key> = level.iter().map(|n| n.key.clone()).collect();
    for name in path {
        let menu = level.into_iter().find(|n| n.control.label == *name).ok_or(No::Gone)?;
        let went = by(&menu, &[Way::Expand, Way::Invoke], until);
        clock::trace(&format!("menu {name}: {went:?}"));
        went?;
        opened.0.push(menu);
        let mut new = Vec::new();
        ears::until(pid, clock::left(until), || {
            // The menu may be a window of its own.
            let now = look(windows(), until).map(items).unwrap_or_default();
            new = now.into_iter().filter(|n| !before.contains(&n.key)).collect();
            let seen: Vec<String> = windows().iter().map(|w| w.class.clone()).collect();
            clock::trace(&format!("  menu: {} new items, windows {seen:?}", new.len()));
            !new.is_empty()
        });
        if new.is_empty() {
            // Notepad takes 3 s for its first one on a slow machine, and answers nothing meanwhile.
            return Err(No::Hung);
        }
        before.extend(new.iter().map(|n| n.key.clone()));
        level = new;
    }
    Ok((level, opened))
}

pub(crate) fn list(
    pid: u32,
    windows: &dyn Fn() -> Vec<Win>,
    which: Menu<'_>,
    until: Moment,
) -> Result<Vec<MenuItem>, No> {
    match which {
        Menu::Under(path) => {
            let (level, _opened) = under(pid, windows, path, until)?;
            let item = |n: &Node| {
                let path = path.iter().cloned().chain([n.control.label.clone()]).collect();
                MenuItem { path, leads: leads(n) }
            };
            Ok(level.iter().map(item).collect())
        }
        // Only what can be seen without opening anything: menus that flash up would disturb the person.
        Menu::Keys(chord) => Ok(shortcut(look(windows(), until)?, chord)),
    }
}

fn shortcut(walk: Walk, chord: &Chord) -> Vec<MenuItem> {
    let stands = |n: &Node| menus::stands_for(&n.element.text(UIA_AcceleratorKeyPropertyId), chord);
    let item = |n: Node| MenuItem { path: vec![n.control.label], leads: false };
    items(walk).into_iter().filter(stands).map(item).collect()
}

/// Opens the way to an item and chooses it.
pub(crate) fn choose(
    pid: u32,
    windows: &dyn Fn() -> Vec<Win>,
    item: &MenuItem,
    in_front: bool,
    until: Moment,
) -> Result<Answer, No> {
    let (last, path) = item.path.split_last().ok_or(No::Gone)?;
    let (level, opened) = under(pid, windows, path, until)?;
    let node = level.into_iter().find(|n| n.control.label == *last).ok_or(No::Gone)?;
    if node.control.disabled {
        return Err(if in_front { No::Disabled } else { No::Front });
    }
    let answer = by(&node, &[Way::Invoke, Way::Toggle, Way::Select, Way::Default], until)?;
    opened.done();
    Ok(answer)
}
