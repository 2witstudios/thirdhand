//! Chrome, Electron and their relatives leave their pages out until they are asked for them.

use engine::hands::Moment;
use engine::view::{Control, Id, Role, View};
use objc2_core_foundation::CFBoolean;

use crate::ax::{El, Lost};
use crate::{clock, kinds, quirks};

/// What Electron's apps wait for. All others refuse it.
const ELECTRON: &str = "AXManualAccessibility";
/// What Chrome waits for. It says that it failed, and works.
const CHROME: &str = "AXEnhancedUserInterface";

/// Whether one app was asked for its pages.
#[derive(Default)]
pub(crate) struct Wake {
    /// When it was first asked since it has a window, and when last.
    asked: Option<(Moment, Moment)>,
    /// Whether nothing is left to ask or to wait for.
    done: bool,
    /// How many controls the last read had.
    size: usize,
    /// Whether what it shows is always a page.
    pages: bool,
    /// Since when it has shown none.
    bare: Option<Moment>,
    /// Whether asking is to be undone.
    undo: bool,
}

impl Wake {
    /// Asks, and asks again as long as no page comes: an app that is still starting forgets it.
    pub(crate) fn ask(&mut self, app: &El, key: &str, until: Moment) {
        let now = clock::now();
        if self.done || self.asked.is_some_and(|(_, last)| now.since(last) < quirks::ASK_AGAIN) {
            return;
        }
        let first = self.asked.map_or(now, |(first, _)| first);
        let yes = CFBoolean::new(true);
        if kinds::chromium(key) {
            self.pages = true;
            let on = app.get(CHROME, until);
            if matches!(on, Err(Lost::Late | Lost::Refused)) {
                return;
            }
            // Someone else, such as VoiceOver, has asked already. Then it isn't ours to undo.
            if !self.undo && on.is_ok_and(|v| v.flag() == Some(true)) {
                clock::trace("its pages were asked for by someone else");
                self.done = true;
                return;
            }
            let _ = app.set(CHROME, yes, until);
            self.undo = true;
        } else {
            match app.set(ELECTRON, yes, until) {
                Err(Lost::Late | Lost::Refused) => return,
                Ok(()) => self.pages = true,
                Err(_) => {
                    self.done = true;
                    return;
                }
            }
        }
        clock::trace("asked for its pages");
        self.asked = Some((first, now));
    }

    /// Whether a page is still to come: the first one, or that of a new tab, which has none for a second or so.
    /// Never for long, since the page of a tab may have crashed.
    /// `coming` is asked only of a window without one, and says whether the browser itself shows that a page comes.
    pub(crate) fn waits(&mut self, view: &View, coming: impl FnOnce() -> bool) -> bool {
        self.wakes(view) || self.bare(view, coming)
    }

    fn bare(&mut self, view: &View, coming: impl FnOnce() -> bool) -> bool {
        let there = view.controls.is_empty() || view.controls.iter().any(|c| c.place.is_page());
        if there || !(self.pages || coming()) {
            self.bare = None;
            return false;
        }
        let now = clock::now();
        now.since(*self.bare.get_or_insert(now)) < quirks::PAGES
    }

    /// The windows that should hold a page and have none, however long that has been so. Asked after [`waits`](Self::waits).
    pub(crate) fn misses(&self, view: &View) -> Vec<(Id, Option<&'static str>)> {
        // What wasn't read may be the page.
        if view.cut || !self.pages && self.bare.is_none() {
            return Vec::new();
        }
        // Where there is no page at all, nobody knows which should hold it: a window without a name isn't told.
        let should = |w: &&[Control]| self.bare.is_some() || w[0].role == Role::Window;
        let windows = view.controls.chunk_by(|_, next| next.depth > 0).filter(should);
        windows.filter(|w| !w.iter().any(|c| c.place.is_page())).map(|w| (w[0].id, None)).collect()
    }

    /// Whether the first pages are still to come. They come in pieces, so two reads have to say the same.
    fn wakes(&mut self, view: &View) -> bool {
        let Some((first, _)) = self.asked.filter(|_| !self.done) else { return false };
        if view.controls.is_empty() {
            // Without a window it has no page yet, and is asked anew once it has one.
            self.asked = None;
            return false;
        }
        let size = view.controls.len();
        let there = view.controls.iter().any(|c| c.place.is_page()) && size == self.size;
        self.size = size;
        self.done = there || clock::now().since(first) > quirks::PAGES;
        !self.done
    }

    /// Undoes it: it slows a browser a little, and window managers move its windows less smoothly.
    pub(crate) fn rest(&mut self, app: &El, until: Moment) {
        if std::mem::take(&mut self.undo) {
            let _ = app.set(CHROME, CFBoolean::new(false), until);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/wake.rs"]
mod tests;
