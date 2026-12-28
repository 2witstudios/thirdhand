//! Where an app's cursor is.

use engine::claims::Cursor;
use engine::view::{Id, Role};
use windows::Win32::UI::Accessibility::{
    UIA_IsTextPatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
};

use crate::desk::{self, Win};
use crate::read::{self, Node};
use crate::session::Session;

/// The focus is on something that isn't told. No control has this number.
const ELSEWHERE: Id = Id(u64::MAX);

impl Session {
    /// Which control has the app's focus. An app behind others has one too.
    pub(crate) fn focus(&self, windows: &[Win]) -> Option<Id> {
        let page = |n: &&Node| n.focused && n.control.in_page() && n.control.role.acts();
        let Some(window) = desk::focus_of(windows.first()?.handle) else {
            // A browser behind others has no window with the focus, and its page still has a control.
            return self.nodes.values().find(page).map(|n| n.control.id);
        };
        let has = |n: &&Node| n.window == window && n.control.role.acts();
        let drawn = |n: &&Node| n.focused && n.control.role.acts();
        let node = self.nodes.values().find(has).or_else(|| self.nodes.values().find(drawn));
        // A list isn't told, only its rows are. Keys pressed in one go to the row that is selected.
        let mut rows = self.nodes.values().filter(|n| n.host == window && n.control.selected);
        let row = rows.next().filter(|n| n.control.role == Role::Row && rows.next().is_none());
        Some(node.or(row).map_or(ELSEWHERE, |n| n.control.id))
    }

    /// Where the cursor is, for the rule. What isn't known to hold no text can be a canvas that is written in.
    pub(crate) fn cursor(&self, windows: &[Win], window: isize) -> Cursor {
        use Role::*;
        let at = self.focus(windows).and_then(|id| self.nodes.get(&id)).and_then(read::again);
        let Some(n) = at.filter(|n| !n.control.secure && desk::root(n.host) == window) else {
            return Cursor::Unknown;
        };
        let ways = [UIA_IsValuePatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId];
        match n.control.role {
            role if role.writes() && ways.iter().any(|p| n.element.yes(*p)) => {
                if n.control.value.is_empty() {
                    Cursor::Free
                } else {
                    Cursor::InText
                }
            }
            Button | Link | Checkbox | Switch | Radio | Tab | Popup | MenuButton | MenuItem | Option
            | Disclosure => Cursor::Free,
            _ => Cursor::Unknown,
        }
    }
}
