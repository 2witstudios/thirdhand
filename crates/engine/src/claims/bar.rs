//! Whether an agent put the cursor into the field of the browser's own that has it, such as the address bar or the one that finds in the
//! page. The person can have left it there with a text of theirs, and a click in the page from behind doesn't always take it away.

use std::collections::BTreeSet;

/// Else every key is refused, and every command that acts on the cursor. It never says what the field holds.
pub const BAR: &str = "Nothing was pressed: the cursor is in a field of the browser's own, such as the address bar, and the person may have been typing there. What works: typing into a control of the page, clicks in the page, a menu item that doesn't act on the cursor, or a window of your own.";

/// The same if the browser names nothing that has the cursor. One does so for the field of a page, another for its address bar.
pub const NOTHING_NAMED: &str = "Nothing was pressed: the browser doesn't say what has the cursor, and it can be a field that the person was typing in. What works: typing into a control of the page, clicks in the page, a menu item that doesn't act on the cursor, or a window of your own.";

/// A field of the browser's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Own {
    /// The window that is in use with it, as the claim counts them.
    pub window: u64,
    /// The window or dialog that it is in itself: that same one, or for a page's question the dialog.
    pub within: u64,
    /// Which one it is there.
    pub field: u64,
}

/// What one agent did for the cursor in one run of a browser.
#[derive(Clone, Default, Debug)]
pub(super) struct Bar {
    /// Where it put the cursor, one in each window at most.
    put: Vec<Own>,
    /// The window that its last command went to, such as the one for the address bar, and which of these fields had the cursor then. Until
    /// it does anything else.
    sent: Option<(u64, Option<Own>)>,
    /// All windows as the step that is on began.
    here: BTreeSet<u64>,
    /// The same as its last action began. Nothing if that isn't its own any more, since another agent did something after it.
    there: Option<BTreeSet<u64>>,
}

impl Bar {
    /// Where the agent comes, and these windows are there already.
    pub(super) fn of(open: &BTreeSet<u64>) -> Bar {
        Bar { here: open.clone(), ..Bar::default() }
    }

    pub(super) fn now(&mut self, open: &BTreeSet<u64>) {
        self.here.clone_from(open);
        self.put.retain(|o| open.contains(&o.window) && open.contains(&o.within));
    }

    pub(super) fn opens(&mut self, open: &BTreeSet<u64>) {
        self.there = Some(open.clone());
    }

    /// It used this field in the window, or something else there.
    pub(super) fn used(&mut self, window: u64, field: Option<Own>) {
        self.put.retain(|o| o.window != window);
        self.put.extend(field);
        (self.sent, self.there) = (None, Some(self.here.clone()));
    }

    pub(super) fn sends(&mut self, window: u64, cursor: Option<Own>, commands: bool) {
        self.used(window, cursor);
        self.sent = commands.then_some((window, cursor));
    }

    pub(super) fn closed(&mut self) {
        self.put.clear();
        (self.sent, self.there) = (None, Some(self.here.clone()));
    }

    pub(super) fn another(&mut self) {
        self.put.clear();
        (self.sent, self.there) = (None, None);
    }

    pub(super) fn may_have_put(&self, window: u64) -> bool {
        let came = self.there.as_ref().is_some_and(|there| !there.contains(&window));
        came || self.put.iter().any(|o| o.window == window) || self.sent.is_some_and(|(w, _)| w == window)
    }

    pub(super) fn may(&self, at: Own) -> Result<(), &'static str> {
        // Once a dialog is answered the cursor is back where the person left it.
        let from = |had: Own| had != at && had.within == at.within;
        let by_its_key = self.sent.is_some_and(|(window, had)| window == at.window && had.is_none_or(from));
        let came_after = self.there.as_ref().is_some_and(|there| !there.contains(&at.within));
        if self.put.contains(&at) || by_its_key || came_after { Ok(()) } else { Err(BAR) }
    }
}
