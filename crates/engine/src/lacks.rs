//! What a step is judged with, and whether some of that wasn't read. A window whose page is missing says nothing of the
//! app's other windows, except where all of them are read for the step: in a browser, and for a dialog or a small window.

use std::ops::Range;

use crate::letters::{readable, spaced};
use crate::phrases::ENDS_ALL;
use crate::says::{asks, behind_too};
use crate::view::{Control, Id, View};

/// Why the page of a minimised window isn't told. Nothing else in the app has to do with that one.
pub const MINIMISED: &str = "its window is minimised, so the browser isn't drawing it";
/// The same while the display is off: to have it in front wouldn't help.
pub const MINIMISED_AND_OFF: &str =
    "its window is minimised and the display is off, so the browser isn't drawing it";

/// Why the page of a window isn't told that lies all under others, as again after a loan of the front. It can still have the cursor.
pub const COVERED: &str = "other windows cover its window, so the browser isn't drawing it";

/// Whether it is a minimised window that this is said of.
pub(crate) fn minimised(why: Option<&str>) -> bool {
    [Some(MINIMISED), Some(MINIMISED_AND_OFF)].contains(&why)
}

/// What an agent hears of a step in a page that isn't told because it could be old. A new tab isn't promised: it may not be drawn either.
pub(crate) fn not_done(why: &str, instead: Option<&str>) -> String {
    let way = match why {
        MINIMISED => "Begin with a `front` step to have it there",
        COVERED => "A piece of its window has to be in sight, and the person can move what lies over it",
        _ => "A new tab may work; if its page isn't drawn either, it has to wait until its page is drawn",
    };
    let other = instead.map(always_so);
    let way = other.as_deref().unwrap_or(way);
    format!("What is known of this page may be old: {why}. Nothing was done. {way}.")
}

fn always_so(other: &str) -> String {
    format!("It is always so in this browser. Use {other} instead")
}

fn says_all(c: &Control) -> bool {
    ends_all(&c.label) || !c.role.writes() && ends_all(&c.value)
}

/// Whether a name or a question is about every window of the app: "Quit", or "Close all windows?".
pub(crate) fn ends_all(words: &str) -> bool {
    let words = spaced(&readable(words));
    ENDS_ALL.has(&words) || words.trim() == "exit"
}

impl View {
    /// Whether there is more than what was read, apart from a missing page. Nothing here says then that something isn't there.
    pub fn partial(&self) -> bool {
        self.cut || self.loading
    }

    /// The windows whose page is missing, without the reason.
    pub(crate) fn without_page(&self) -> Vec<Id> {
        self.pageless.iter().map(|(id, _)| *id).collect()
    }

    /// What is said of a page that is missing, with the reason if there is one.
    pub(crate) fn pageless_says(&self) -> Option<String> {
        let why = self.pageless.iter().map(|(_, why)| *why).max()?;
        let (why, so) = why.map_or((String::new(), ", so there"), |why| (format!(": {why}"), ". There"));
        let other = self.instead.map(|other| format!(" {}.", always_so(other))).unwrap_or_default();
        Some(format!(
            "A window of this app has no page that can be read{why}{so} may be more in it than is told here.{other}"
        ))
    }

    /// The same, if the page is there and isn't told because it could be old.
    pub(crate) fn undrawn(&self) -> Option<String> {
        self.pageless_says().filter(|_| self.pageless.iter().any(|(_, why)| why.is_some()))
    }

    /// Why the page of this window isn't told, if it is there and could be old.
    pub(crate) fn why(&self, window: &[Control]) -> Option<&'static str> {
        let first = window.first()?.id;
        self.pageless.iter().find(|(id, _)| *id == first)?.1
    }

    /// Whether this control was in a window whose page is missing now.
    pub(crate) fn lost(&self, c: &Control, before: &View) -> bool {
        let mut windows = before.controls.chunk_by(|_, next| next.depth > 0);
        let its = windows.find(|window| window.iter().any(|o| o.id == c.id));
        its.is_some_and(|window| self.pageless.iter().any(|(id, _)| *id == window[0].id))
    }

    /// Whether some of what stands around a step is missing. Nothing around it: nobody knows, so any missing page counts.
    pub(crate) fn lacks(&self, around: &[Control]) -> bool {
        // A question that is about them all counts them all.
        let every = asks(around) && around.len() < self.controls.len() && around.iter().any(says_all);
        let around = behind_too(self, around);
        let has = |all: &[Control], one: &Control| all.iter().any(|c| c.id == one.id);
        // Beside other windows a minimised one counts only for itself, and a covered one where it is known what the step is about.
        let beside = |w: &[Control]| {
            let why = self.why(w);
            let alone = around.first().is_some_and(|c| has(w, c)) && around[1..].iter().all(|c| c.depth > 0);
            let apart = minimised(why) || why == Some(COVERED) && !around.is_empty();
            apart && w.len() < self.controls.len() && !alone && !every
        };
        let mut missing = self.missing().map(|w| &self.controls[w]).filter(|w| !beside(w));
        self.partial()
            || missing.any(|w| has(around, &w[0]) || around.first().is_none_or(|first| has(w, first)))
    }

    /// Where reading ended, for the control that stands there: at the end of all, or of its window if its page is missing.
    pub(crate) fn ended(&self, at: usize) -> Option<usize> {
        let window = self.missing().find(|w| w.contains(&at)).map(|w| w.end);
        if self.partial() { Some(self.controls.len()) } else { window }
    }

    /// The windows whose page is missing.
    fn missing(&self) -> impl Iterator<Item = Range<usize>> {
        let pageless = self.without_page();
        let first = (0..self.controls.len()).filter(move |at| pageless.contains(&self.controls[*at].id));
        first.map(|at| at..at + 1 + self.controls[at + 1..].iter().take_while(|c| c.depth > 0).count())
    }
}
