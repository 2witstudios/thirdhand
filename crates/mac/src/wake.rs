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
        assert!(!Wake::default().waits(&view(&[&own]), || false), "an app without pages");
        let mut wake = Wake { asked: Some((clock::now(), clock::now())), ..Wake::default() };
        assert!(wake.waits(&view(&[&own]), || false) && wake.waits(&view(&[&own]), || false));
        assert!(
            wake.waits(&view(&[&own, &page]), || false) && wake.waits(&view(&[&own, &page, &page]), || false)
        );
        assert!(!wake.waits(&view(&[&own, &page, &page]), || false));
        let mut other = Wake::default();
        assert!(other.waits(&view(&[&own]), || true), "Safari says itself that one comes");
        assert!(!other.waits(&view(&[&own]), || false) && other.bare.is_none(), "or that none does");
        assert!(!other.waits(&view(&[&own, &page]), || panic!("it has its page, so nothing is asked")));
        wake.pages = true;
        assert!(wake.waits(&view(&[&own]), || false), "a new tab has no page yet");
        assert!(!wake.waits(&view(&[&own, &page]), || false) && wake.bare.is_none());
        assert!(!wake.waits(&view(&[]), || false), "no window, no page");
        let mut starts = Wake { asked: Some((clock::now(), clock::now())), ..Wake::default() };
        assert!(
            !starts.waits(&view(&[]), || false) && starts.asked.is_none() && !starts.done,
            "it has no window yet"
        );
        let long_ago = Moment(clock::now().0 - quirks::PAGES * 2);
        wake.bare = Some(long_ago);
        assert!(!wake.waits(&view(&[&own]), || false), "a tab whose page crashed has none for good");
        assert!(
            !Wake { asked: Some((long_ago, long_ago)), ..Wake::default() }.waits(&view(&[&own]), || false)
        );
    }
}
