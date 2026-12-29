//! Where an app's cursor is.

use engine::claims::Cursor;
use engine::view::{Id, Role};
use windows::Win32::UI::Accessibility::{
    UIA_IsTextPatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
};

use crate::classic;
use crate::desk::{self, Win};
use crate::read::{self, Node};
use crate::session::Session;
use crate::uia;

/// The focus is on something that isn't told. No control has this number.
const ELSEWHERE: Id = Id(u64::MAX);

impl Session {
    /// Which control of the window in use has the focus. Behind others hardly any app says: a page of a browser does, but
    /// each of its windows says so of its own, and also while the cursor is in the address bar.
    pub(crate) fn focus(&self, windows: &[Win]) -> Option<Id> {
        let window = desk::focus_of(windows.first()?.handle)?;
        // The field in a box with a list isn't told, only the box is.
        let inside =
            |n: &Node| n.control.role == Role::Combo && classic::field(n).is_some_and(|(f, _)| f == window);
        let has = |n: &&Node| n.control.role.acts() && (n.window == window || inside(n));
        let node = self.nodes.values().find(has).or_else(|| self.drawn(desk::root(window)));
        // A list isn't told, only its rows are. Keys pressed in one go to the row that is selected.
        let mut rows = self.nodes.values().filter(|n| n.host == window && n.control.selected);
        let row = rows.next().filter(|n| n.control.role == Role::Row && rows.next().is_none());
        Some(node.or(row).map_or(ELSEWHERE, |n| n.control.id))
    }

    /// The one in this window that says itself that it has the focus. The browser's own say so only while it is true, so they
    /// go before the page's. What lies in another goes before that, and two side by side tell nothing.
    fn drawn(&self, window: isize) -> Option<&Node> {
        let says = |n: &&Node| n.focused && n.control.role.acts() && desk::root(n.host) == window;
        let how = |n: &&Node| (!n.control.in_page(), n.control.depth);
        let mut all: Vec<&Node> = self.nodes.values().filter(says).collect();
        all.sort_by_key(how);
        let last = all.pop()?;
        all.pop().is_none_or(|n| how(&n) != how(&last)).then_some(last)
    }

    /// Whether the cursor is still where it was as this was judged. What an app draws has no window of its own, so what [`focus`]
    /// says of it is as old as the last look: here its control is asked again. If that had said nothing, whoever has it now
    /// mustn't be another one that was told.
    ///
    /// [`focus`]: Session::focus
    pub(crate) fn still(&self, judged: Option<Id>) -> bool {
        let known = judged.and_then(|id| self.nodes.get(&id));
        if let Some(n) = known.filter(|n| n.focused) {
            return read::again(n).is_some_and(|now| now.focused);
        }
        let Some(now) = uia::focused().map(|e| (e.number_in_system(), read::sort(&e).0)) else { return true };
        !self.nodes.values().any(|n| n.key == now && n.control.role.acts() && Some(n.control.id) != judged)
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
