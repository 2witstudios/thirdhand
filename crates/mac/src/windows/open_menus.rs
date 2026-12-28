//! Which menus an app has open. No app is asked, only the window server.

use objc2_core_graphics::{CGWindowLevelForKey, CGWindowLevelKey, CGWindowListOption};

use super::{HERE, Window, shown};

/// Whether the app has a menu on the screen. If it can't be known, it isn't taken to be shut.
pub(crate) fn menu_is_open(pid: i32) -> bool {
    let all = shown(HERE);
    all.is_empty() || menus(&all, pid).next().is_some()
}

/// The numbers of the menus among these that are this app's.
fn menus(all: &[(Window, i64)], pid: i32) -> impl Iterator<Item = i64> {
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    all.iter().filter(move |(w, at)| w.pid == pid && *at == level).map(|(w, _)| w.id)
}

/// The menus an app has before a list of its opens, on any desktop. macOS 26 keeps one that nobody can see, so there an open one is
/// known only by being new (run 52221833586).
pub(crate) struct Menus {
    pub(crate) pid: i32,
    pub(crate) before: Vec<i64>,
}

impl Menus {
    pub(crate) fn of(pid: i32) -> Menus {
        Menus { pid, before: menus(&shown(CGWindowListOption::OptionAll), pid).collect() }
    }

    /// Whether another one is open now, on this desktop or on another, where it takes the person's keys unseen.
    pub(crate) fn open(&self) -> Open {
        self.among(&shown(HERE), &shown(CGWindowListOption::OptionAll))
    }

    fn among(&self, here: &[(Window, i64)], all: &[(Window, i64)]) -> Open {
        if menus(here, self.pid).next().is_some() || menus(all, self.pid).any(|id| !self.before.contains(&id))
        {
            Open::Yes
        } else if here.is_empty() || all.is_empty() {
            Open::Untold
        } else {
            Open::No
        }
    }
}

/// Whether a menu is open, by the window server.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Open {
    Yes,
    No,
    /// It says nothing of any window.
    Untold,
}

#[cfg(test)]
#[path = "../../tests/unit/open_menus.rs"]
mod tests;
