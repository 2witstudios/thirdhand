//! Where an app's cursor is.

use engine::claims::Cursor;
use engine::hands::Moment;
use engine::view::{Id, Role};
use windows::Win32::UI::Accessibility::{
    UIA_IsTextPatternAvailablePropertyId, UIA_IsValuePatternAvailablePropertyId,
};

use crate::desk::{self, Win};
use crate::read::{self, Node};
use crate::session::Session;
use crate::uia;
use crate::{classic, clock};

/// The focus is on something that isn't told. No control has this number.
const ELSEWHERE: Id = Id(u64::MAX);

/// Whether this window is the control's own. The field in a box with a list isn't told, only the box is.
fn owns(n: &Node, window: isize) -> bool {
    n.window == window || n.control.role == Role::Combo && classic::field(n).is_some_and(|(f, _)| f == window)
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
    /// wasn't told may have it only for a key that `types` nothing. What a control says of itself counts only with the system's own word,
    /// as two can say it at once, and the key goes to one of them. Test: `app/windows/suite/claims.py`.
    ///
    /// [`focus`]: Session::focus
    pub(crate) fn still(&self, judged: Option<Id>, types: bool, until: Moment) -> bool {
        let known = judged.and_then(|id| self.nodes.get(&id)).cloned();
        let front = desk::front().and_then(desk::focus_of);
        if known.as_ref().is_some_and(|n| front.is_some_and(|w| owns(n, w))) {
            clock::trace("STILL by its window");
            return true;
        }
        let known_sort = known.as_ref().map_or(0, |n| n.key.1);
        let (own, key) = (known.clone().filter(|n| n.focused), known.map(|n| n.key));
        let system = || uia::focused().map(|e| (e.number_in_system(), read::sort(&e).0));
        // The trial: the old answer decides. The new one is that, and Windows' own word beside it, by the same moment.
        let (claims, sort, left) = (own.is_some(), known_sort, clock::left(until).as_millis());
        let seen = std::sync::Arc::new(std::sync::Mutex::new((None, 0)));
        let tell = seen.clone();
        let named = clock::in_time(until, move || {
            let began = std::time::Instant::now();
            let old = match own {
                Some(n) => read::again(&n).filter(|n| n.focused).map(|n| n.key),
                None => system(),
            };
            *tell.lock().unwrap() = (Some(old.clone()), began.elapsed().as_micros());
            Some(if claims { system() } else { old })
        });
        let (old, took) = seen.lock().unwrap().clone();
        let now = old.clone().flatten();
        let fits = |k: &Option<read::Key>| k.is_some() && (*k == key || !types);
        let new = named.clone().flatten() == now && now.is_some();
        clock::trace(&format!(
            "STILL claims {claims} old {} new {new} fits {} judged {sort} named {:?} oldlate {} newlate {} took {took} left {left} types {types}",
            now.is_some(),
            fits(&now),
            named.as_ref().and_then(|n| n.as_ref().map(|k| k.1)),
            old.is_none(),
            named.is_none()
        ));
        let Some(now) = now else { return false };
        let told = || self.nodes.values().any(|n| n.key == now && n.control.role.acts());
        key.as_ref() == Some(&now) || !types && !told()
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
