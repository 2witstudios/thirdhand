//! Where an app's cursor is.

use engine::claims::Cursor;
use engine::hands::Moment;
use engine::view::{Id, Role};
use windows::Win32::UI::Accessibility::{
    TreeScope_Subtree, UIA_HasKeyboardFocusPropertyId, UIA_IsTextPatternAvailablePropertyId,
    UIA_IsValuePatternAvailablePropertyId,
};

use crate::classic;
use crate::desk::{self, Win};
use crate::read::{self, Node};
use crate::session::Session;
use crate::{clock, uia};

/// The focus is on something that isn't told. No control has this number.
const ELSEWHERE: Id = Id(u64::MAX);

/// Whether this window is the control's own. The field in a box with a list isn't told, only the box is.
fn owns(n: &Node, window: isize) -> bool {
    n.window == window || n.control.role == Role::Combo && classic::field(n).is_some_and(|(f, _)| f == window)
}

/// Trial: whether nothing extra is asked before a key, as that takes time and the fault may be gone by then.
pub(crate) fn quiet() -> bool {
    std::env::var_os("TRIAL_QUIET").is_some()
}

impl Session {
    /// Which control of the window in use has the focus. Behind others hardly any app says: a page of a browser does, but
    /// each of its windows says so of its own, and also while the cursor is in the address bar.
    pub(crate) fn focus(&self, windows: &[Win]) -> Option<Id> {
        let window = desk::focus_of(windows.first()?.handle)?;
        let has = |n: &&Node| n.control.role.acts() && owns(n, window);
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

    /// Whether the cursor is still where it was as this was judged, asked right before a key. What an app draws has no window of its own,
    /// so what [`focus`] says of it is as old as the last look: here the app is asked again. No answer in time is a no. Something that
    /// wasn't told may have it only for a key that `types` nothing.
    ///
    /// [`focus`]: Session::focus
    pub(crate) fn still(&self, judged: Option<Id>, types: bool, until: Moment) -> bool {
        let known = judged.and_then(|id| self.nodes.get(&id)).cloned();
        let front = desk::front().and_then(desk::focus_of);
        if known.as_ref().is_some_and(|n| front.is_some_and(|w| owns(n, w))) {
            clock::trace("STILL by its window alone");
            return true;
        }
        clock::trace(if known.as_ref().is_some_and(|n| n.focused) {
            "STILL asks that control alone"
        } else {
            "STILL asks the system"
        });
        let (own, key) = (known.clone().filter(|n| n.focused), known.map(|n| n.key));
        let now = uia::in_time(until, move || match own {
            Some(n) => read::again(&n).filter(|n| n.focused).map(|n| n.key),
            None => uia::focused().map(|e| (e.number_in_system(), read::sort(&e).0)),
        });
        let Some(now) = now else {
            clock::trace("STILL no answer");
            return false;
        };
        let told = || self.nodes.values().any(|n| n.key == now && n.control.role.acts());
        key.as_ref() == Some(&now) || !types && !told()
    }

    /// Trial: every control that said at the look that it has the focus, and what the system says now. No text.
    pub(crate) fn trial(&self, when: &str) {
        if quiet() {
            return;
        }
        for n in self.nodes.values().filter(|n| n.focused) {
            let c = &n.control;
            clock::trace(&format!(
                "SAYS {when}: {:?} {:?}, in the page {}, {} deep, a password's {}",
                c.id,
                c.role,
                c.in_page(),
                c.depth,
                c.secure
            ));
        }
        let now = uia::focused().map(|e| {
            let key = (e.number_in_system(), read::sort(&e).0);
            let told = self.nodes.values().find(|n| n.key == key);
            let told = told.map(|n| (n.control.id, n.control.role, n.control.in_page(), n.focused));
            // SAFETY: ordinary calls.
            let kind = unsafe {
                (
                    e.ask(|e| e.CurrentControlType()).ok(),
                    e.ask(|e| e.CurrentFrameworkId()).ok().map(|s| s.to_string()),
                )
            };
            format!("{kind:?}, a password's {}, told as {told:?}", e.secure())
        });
        clock::trace(&format!("SYSTEM {when}: {now:?}"));
    }

    /// Trial: everything in the window that says now that it has the focus.
    pub(crate) fn claims(window: isize) {
        if quiet() {
            return;
        }
        let all = || -> windows::core::Result<Vec<String>> {
            let Ok(uia) = uia::uia() else { return Ok(vec!["no UI Automation".into()]) };
            // SAFETY: ordinary calls, and an index within the bounds.
            unsafe {
                let has = uia.api.CreatePropertyCondition(UIA_HasKeyboardFocusPropertyId, &true.into())?;
                let all = uia.api.ElementFromHandle(desk::at(window))?.FindAll(TreeScope_Subtree, &has)?;
                (0..all.Length()?)
                    .map(|i| {
                        let e = all.GetElement(i)?;
                        Ok(format!(
                            "{:?} by {} class {} password {:?}",
                            e.CurrentControlType()?,
                            e.CurrentFrameworkId()?,
                            e.CurrentClassName()?,
                            e.CurrentIsPassword()?
                        ))
                    })
                    .collect()
            }
        };
        clock::trace(&format!("CLAIMS right after the key: {:?}", all()));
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
