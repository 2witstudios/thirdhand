//! Shuts an app's list, and hits nothing else of the app with it.

use engine::hands::Moment;

use super::items;
use crate::ax::{El, Lost};
use crate::windows::{Menus, Open};
use crate::{clock, keys, quirks};

/// What one list was told already.
#[derive(Default)]
pub(crate) struct Shut {
    /// When it was told to shut, first and last.
    told: Option<(Moment, Moment)>,
    escaped: bool,
}

impl Shut {
    /// Tells it to shut, by its own menu if the app says that it has one. The key goes to whatever has the app's cursor, so to the form if
    /// the list is just shutting. So it goes once at most, only if `key` says so, and only while the app answers and the list is seen
    /// open and still names what is in it: one that is shut names nothing.
    pub(crate) fn tell(&mut self, menus: &Menus, menu: Result<Option<&El>, Lost>, key: bool, until: Moment) {
        let now = clock::now();
        if let Ok(Some(menu)) = menu
            && self.told.is_none_or(|(_, last)| now.since(last) >= quirks::ASKS)
        {
            let _ = menu.perform("AXCancel", until);
            self.told = Some((self.told.map_or(now, |(first, _)| first), now));
        }
        let waited = self.told.is_none_or(|(first, _)| clock::now().since(first) >= quirks::MENU_CLOSES);
        if !key || self.escaped || !waited || clock::left(until).is_zero() {
            return;
        }
        let soon = until.min(clock::now() + quirks::ASKS);
        // A browser's menu takes only the key, and isn't a part of any button.
        let open = match menu {
            Ok(Some(menu)) => !items(menu, soon).is_empty(),
            Ok(None) => El::app(menus.pid).get("AXRole", soon).is_ok(),
            Err(_) => false,
        };
        if open && menus.open() == Open::Yes {
            self.escaped = true;
            clock::trace("a list: it didn't shut, so it gets Escape");
            keys::escape(menus.pid);
        }
    }
}
