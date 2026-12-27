//! Chrome, Electron and their relatives leave their pages out until they are asked for them.

use hands::{Moment, View};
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
    /// When it was asked, if it was us and it has a page to bring.
    asked: Option<Moment>,
    /// Whether nothing is left to ask or to wait for.
    done: bool,
    /// How many controls the last read had.
    size: usize,
    /// Whether asking is to be undone.
    undo: bool,
}

impl Wake {
    /// Asks once for each run of an app.
    pub(crate) fn ask(&mut self, app: &El, key: &str, until: Moment) {
        if self.done || self.asked.is_some() {
            return;
        }
        let yes = CFBoolean::new(true);
        // Someone else, such as VoiceOver, may have asked already. Then it isn't ours to undo.
        if kinds::chromium(key) {
            let on = app.get(CHROME, until);
            if matches!(on, Err(Lost::Late)) {
                return;
            }
            if on.is_ok_and(|v| v.flag() == Some(true)) {
                self.done = true;
                return;
            }
            let _ = app.set(CHROME, yes, until);
            self.undo = true;
            self.asked = Some(clock::now());
        } else {
            match app.set(ELECTRON, yes, until) {
                Err(Lost::Late) => {}
                Ok(()) => self.asked = Some(clock::now()),
                Err(_) => self.done = true,
            }
        }
    }

    /// Whether the pages are still to come. They come in pieces, so two reads have to say the same.
    pub(crate) fn waits(&mut self, view: &View) -> bool {
        let Some(asked) = self.asked.filter(|_| !self.done) else { return false };
        let size = view.controls.len();
        let there = view.controls.iter().any(|c| c.place.is_page()) && size == self.size;
        self.size = size;
        self.done = there || view.controls.is_empty() || clock::now().since(asked) > quirks::PAGES;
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
mod tests {
    use hands::{Control, Place};

    use super::*;

    #[test]
    fn a_read_counts_once_the_page_is_there_and_grows_no_more() {
        let own = Control::default();
        let page = Control { place: Place::page("https://example.com/", None), ..Control::default() };
        let view = |controls: &[&Control]| View {
            controls: controls.iter().map(|c| (*c).clone()).collect(),
            ..View::default()
        };
        assert!(!Wake::default().waits(&view(&[&own])), "an app without pages");
        let mut wake = Wake { asked: Some(clock::now()), ..Wake::default() };
        assert!(wake.waits(&view(&[&own])) && wake.waits(&view(&[&own])));
        assert!(wake.waits(&view(&[&own, &page])) && wake.waits(&view(&[&own, &page, &page])));
        assert!(!wake.waits(&view(&[&own, &page, &page])));
        assert!(!wake.waits(&view(&[&own])), "from then on it is read as it is");
        let long_ago = Moment(clock::now().0 - quirks::PAGES * 2);
        assert!(!Wake { asked: Some(long_ago), ..Wake::default() }.waits(&view(&[&own])));
    }
}
