//! Shuts an app's list, and hits nothing else of the app with it.

use engine::hands::Moment;

use super::items;
use crate::ax::{El, Lost};
use crate::windows::{Menus, Open};
use crate::{clock, keys, quirks};

/// What one list was told already, and what it had.
#[derive(Default)]
pub(crate) struct Shut {
    /// When it was told to shut, first and last.
    told: Option<(Moment, Moment)>,
    /// Whether its button ever had a menu inside. If then it has none any more, the list is shut, though its window can still be seen.
    pub(super) had: bool,
    escaped: bool,
}

impl Shut {
    /// Tells it to shut, by its own menu if the app says that it has one. The key goes to whatever has the app's cursor, so to the form if
    /// the list is just shutting. So it goes once at most, and only if `key` says so and [`Self::wants_key`] does. It was first seen at
    /// `seen`.
    pub(crate) fn tell(
        &mut self,
        menus: &mut Menus,
        menu: Result<Option<&El>, Lost>,
        seen: Moment,
        key: bool,
        until: Moment,
    ) {
        let now = clock::now();
        if let Ok(Some(menu)) = menu {
            self.had = true;
            if self.told.is_none_or(|(_, last)| now.since(last) >= quirks::ASKS) {
                let _ = menu.perform("AXCancel", until);
                self.told = Some((self.told.map_or(now, |(first, _)| first), now));
            }
        }
        if !key
            || !self.wants_key(menu.map(|menu| menu.is_some()), seen, clock::now())
            || clock::left(until).is_zero()
        {
            return;
        }
        let soon = until.min(clock::now() + quirks::ASKS);
        // One that is shut names nothing any more. And an app that is busy would take the key only later.
        let open = match menu {
            Ok(Some(menu)) => !items(menu, soon).is_empty(),
            _ => El::app(menus.pid).get("AXRole", soon).is_ok(),
        };
        if open && menus.open() == Open::Yes {
            self.escaped = true;
            clock::trace("a list: it didn't shut, so it gets Escape");
            keys::escape(menus.pid);
        }
    }

    /// Whether only the key is left, by what the app says of its menu: that there is one, none, or nothing. A menu that was told to shut
    /// has its time for it. A browser's takes no word and isn't a part of any button, so for that the time runs from when it was seen.
    fn wants_key(&self, menu: Result<bool, Lost>, seen: Moment, now: Moment) -> bool {
        let from = match menu {
            Ok(true) => self.told.map(|(first, _)| first),
            Ok(false) if !self.had => Some(seen),
            Ok(false) | Err(_) => None,
        };
        !self.escaped && from.is_some_and(|from| now.since(from) >= quirks::MENU_CLOSES)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shut.rs"]
mod tests;
