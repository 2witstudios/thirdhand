//! Chrome, Electron and their relatives leave their pages out until they are asked for them.

use engine::hands::Moment;
use engine::view::View;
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
            let on = app.get(CHROME, until);
            if matches!(on, Err(Lost::Late)) {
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
                Err(Lost::Late) => return,
                Ok(()) => {}
                Err(_) => {
                    self.done = true;
                    return;
                }
            }
        }
        clock::trace("asked for its pages");
        self.asked = Some((first, now));
    }

    /// Whether the pages are still to come. They come in pieces, so two reads have to say the same.
    pub(crate) fn waits(&mut self, view: &View) -> bool {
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
mod tests {
    use engine::place::Place;
    use engine::view::Control;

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
        let mut wake = Wake { asked: Some((clock::now(), clock::now())), ..Wake::default() };
        assert!(wake.waits(&view(&[&own])) && wake.waits(&view(&[&own])));
        assert!(wake.waits(&view(&[&own, &page])) && wake.waits(&view(&[&own, &page, &page])));
        assert!(!wake.waits(&view(&[&own, &page, &page])));
        assert!(!wake.waits(&view(&[&own])), "from then on it is read as it is");
        let mut starts = Wake { asked: Some((clock::now(), clock::now())), ..Wake::default() };
        assert!(!starts.waits(&view(&[])) && starts.asked.is_none() && !starts.done, "it has no window yet");
        let long_ago = Moment(clock::now().0 - quirks::PAGES * 2);
        assert!(!Wake { asked: Some((long_ago, long_ago)), ..Wake::default() }.waits(&view(&[&own])));
    }
}
