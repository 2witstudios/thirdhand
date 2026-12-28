//! Menu bars that apps draw themselves. Nobody knows what is in a menu there until it has been opened, so
//! it is opened from behind, read, and closed again.

use std::collections::HashSet;
use std::sync::mpsc::channel;

use engine::chord::Chord;
use engine::hands::{Answer, Menu, MenuItem, Moment};
use engine::view::Role;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::IDispatch;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{OBJID_CLIENT, WM_CANCELMODE};
use windows::core::Interface;

use crate::act::{Way, by, turn};
use crate::desk::Win;
use crate::read::{Key, Node, Walk};
use crate::rows::{Lists, Tables};
use crate::session::{Session, walk};
use crate::{No, bar, clicks, clock, desk, ears, focus, menus, quirks};

/// Only what is in view, which menus are. Asking long lists for all their rows would take the time.
fn look(windows: Vec<Win>, until: Moment) -> Result<Walk, No> {
    walk(windows, Some(Tables::new()), None, Lists::new(), Vec::new(), until)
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
            if turn(&menu, &[Way::Collapse], self.1).is_err() {
                // The system's own word to a window for closing whatever it has open.
                desk::post(menu.host, WM_CANCELMODE, 0, 0);
            }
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

/// More things inside each other than any window has around its menu bar.
const DEEPEST: usize = 50;

/// Presses a menu's button in the older way for programs that help people. The menu bars that Chromium draws
/// for Electron's apps know no other.
fn press_there(menu: &Node, until: Moment) -> Result<Answer, No> {
    // SAFETY: an ordinary call.
    let place = menu.element.ask(|e| unsafe { e.CurrentBoundingRectangle() }).map_err(|_| No::Gone)?;
    let (host, name) = (menu.host, menu.control.label.clone());
    let (x, y) = ((place.left + place.right) / 2, (place.top + place.bottom) / 2);
    let (tell, done) = channel();
    std::thread::spawn(move || {
        let _ = tell.send(press_at(host, x, y, &name).is_ok());
    });
    match done.recv_timeout(clock::left(until)) {
        Ok(true) => Ok(Answer::Shown),
        Ok(false) => Err(No::Cannot("its menu can't be opened from behind")),
        Err(_) => Ok(Answer::Silent),
    }
}

/// Finds what has this name at this place of a window, whatever lies over it, and presses it.
fn press_at(host: isize, x: i32, y: i32, name: &str) -> windows::core::Result<()> {
    let mut found = std::ptr::null_mut();
    // SAFETY: the interface asked for is the one it is taken as, and the rest are ordinary calls on it.
    unsafe {
        let content = OBJID_CLIENT.0 as u32;
        AccessibleObjectFromWindow(desk::at(host), content, &IAccessible::IID, &mut found)?;
        let mut here = IAccessible::from_raw(found);
        // Each answers with the one inside it, the last with itself.
        for _ in 0..DEEPEST {
            let Ok(inside) = IDispatch::try_from(&here.accHitTest(x, y)?) else { break };
            here = inside.cast()?;
        }
        let itself = VARIANT::from(0);
        if here.get_accName(&itself)? != *name {
            return Err(E_FAIL.into());
        }
        here.accDoDefaultAction(&itself)
    }
}

/// Not that the app hangs: this is said after its menu was opened.
const EMPTY: No = No::Cannot("its menu was opened, and nothing came in it in time. The item wasn't chosen");

/// The first menu of this name. In this window, if it was judged: the order of an app's windows can change at any time.
fn first<T>(
    menus: Vec<T>,
    named: impl Fn(&T) -> bool,
    judged: Option<isize>,
    of: impl Fn(&T) -> isize,
) -> Option<T> {
    menus.into_iter().find(|m| named(m) && judged.is_none_or(|window| of(m) == window))
}

/// What is in the menu under this path, with the menus that had to be opened for it.
fn under(
    pid: u32,
    windows: &dyn Fn() -> Vec<Win>,
    mut judged: Option<isize>,
    path: &[String],
    until: Moment,
) -> Result<(Vec<Node>, Opened), No> {
    let mut opened = Opened(Vec::new(), until);
    let mut level = items(look(windows(), until)?);
    let mut before: HashSet<Key> = level.iter().map(|n| n.key.clone()).collect();
    for name in path {
        // Only the bar is in the window itself. A menu can be a window of its own.
        let (named, of) = (|n: &Node| n.control.label == *name, |n: &Node| desk::root(n.host));
        let menu = first(level, named, judged.take(), of).ok_or(No::Gone)?;
        focus::may_open(&menu)?;
        let before_it = windows().len();
        let _ = clicks::watch(pid);
        let went = turn(&menu, &[Way::Expand, Way::Invoke], until);
        let older = matches!(went, Err(No::Cannot(_)));
        if older { press_there(&menu, until) } else { went }?;
        let mut again = older.then(|| clock::now() + quirks::REOPENS);
        opened.0.push(menu.clone());
        let mut new = Vec::new();
        ears::until(pid, clock::left(until), || {
            // The menu may be a window of its own.
            let now = look(windows(), until).map(items).unwrap_or_default();
            new = now.into_iter().filter(|n| !before.contains(&n.key)).collect();
            let shut = new.is_empty() && windows().len() <= before_it;
            if shut && again.take_if(|a| clock::left(*a).is_zero()).is_some() {
                let _ = press_there(&menu, until);
            }
            !new.is_empty()
        });
        if new.is_empty() {
            return Err(EMPTY);
        }
        before.extend(new.iter().map(|n| n.key.clone()));
        level = new;
    }
    Ok((level, opened))
}

pub(crate) fn list(
    pid: u32,
    windows: &dyn Fn() -> Vec<Win>,
    judged: Option<isize>,
    which: Menu<'_>,
    until: Moment,
) -> Result<Vec<MenuItem>, No> {
    match which {
        Menu::Under(path) => {
            // Notepad takes 3 s for its first one on a slow machine, and answers nothing meanwhile. Reading is asked again.
            let slow = |no| if no == EMPTY { No::Hung } else { no };
            let (level, _opened) = under(pid, windows, judged, path, until).map_err(slow)?;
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

/// The window whose menu is opened for this path, once it is judged: the first with one of that name.
pub(crate) fn window_of(s: &Session, path: &[String], until: Moment) -> Result<isize, No> {
    let (named, of) = (|n: &Node| Some(&n.control.label) == path.first(), |n: &Node| desk::root(n.host));
    first(items(look(s.in_order(), until)?), named, None, of).map(|n| of(&n)).ok_or(No::Gone)
}

/// Opens the way to an item and chooses it.
pub(crate) fn choose(s: &mut Session, item: &MenuItem, until: Moment) -> Result<Answer, No> {
    let (last, path) = item.path.split_last().ok_or(No::Gone)?;
    let window = window_of(s, &item.path, until)?;
    s.sure_of_item(window)?;
    let (level, opened) = under(s.pid, &|| s.in_order(), Some(window), path, until)?;
    let node = level.into_iter().find(|n| n.control.label == *last).ok_or(No::Gone)?;
    if node.control.disabled {
        return Err(if s.in_front() { No::Disabled } else { No::Front });
    }
    // The menu can have taken seconds to open.
    let closes = menus::closes(&node.element.text(UIA_AcceleratorKeyPropertyId));
    s.sure_of_item(window)?;
    let cursor = if desk::front() == Some(window) { bar::may(s, window, until)? } else { None };
    s.sent(window, closes, cursor, true);
    let answer = by(&node, &[Way::Invoke, Way::Toggle, Way::Select, Way::Default], until)?;
    opened.done();
    Ok(answer)
}

#[cfg(test)]
#[path = "../tests/unit/bars.rs"]
mod tests;
