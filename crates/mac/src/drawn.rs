//! Whether a browser draws a page now. Chromium goes on telling one that it doesn't draw as it last was, without a word: a button in it can
//! have become another meanwhile (measured: covered, minimised and with the display off, run 52437220106). So nothing in such a page is read
//! or used. It counts as drawn only if some of its window can be seen on a display that is on; what can't be known counts as not drawn.

use engine::hands::Moment;
use engine::view::{Control, Id, View};
use engine::{COVERED, MINIMISED, MINIMISED_AND_OFF};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

use crate::act::No;
use crate::ax::{El, Lost};
use crate::{clock, quirks, windows};

const OFF: &str = "the display is off, so the browser isn't drawing it";
const NOT: &str = "the browser isn't drawing it";
const UNKNOWN: &str = "it can't be told whether the browser is drawing it";
/// Said right before a step. It isn't tried again by itself: what it was judged by may be old.
const WENT: No = No::Cannot(
    "just before this step the browser stopped drawing the page, so what is known of it may be old. Nothing was done. Look again",
);

/// What only WebKit answers of a page, by its source and by those of Chromium and Firefox. That it is answered counts, and not what.
const WEBKIT: &str = "AXPreventKeyboardDOMEventDispatch";
/// What Chromium answers of everything, in Electron's apps too. One that answers both isn't known, and one that answers neither isn't either.
const CHROMIUM: &str = "ChromeAXNodeId";

/// The windows whose page was told, to be asked again before a step.
#[derive(Default)]
pub(crate) struct Drawn {
    /// Whether the app has shown a page, once it was read.
    pages: Option<bool>,
    told: Vec<(El, Vec<Id>)>,
}

/// Whether pages of this engine in sight were tried, and none was old. No list of browsers, but WebKit was tried in Safari alone.
fn tried(chromium: bool, webkit: bool, in_safari: bool) -> bool {
    chromium != webkit && (chromium || in_safari)
}

impl Drawn {
    /// What keeps the pages of these windows from being drawn, before they are read. Not asked for an app that has shown none.
    pub(crate) fn before(&self, roots: &[El], until: Moment) -> Vec<Option<&'static str>> {
        if self.pages == Some(false) { Vec::new() } else { hidden(roots, until) }
    }

    /// Takes the pages out that aren't drawn, or weren't as reading began. True if it has to be read once more, as only now it is known that
    /// this has to be asked first. `el` finds what a control stands for.
    pub(crate) fn leaves_out(
        &mut self,
        view: &mut View,
        before: &[Option<&'static str>],
        roots: &[El],
        el: impl Fn(Id) -> Option<El>,
        in_safari: bool,
        until: Moment,
    ) -> bool {
        self.told.clear();
        let known = self.pages;
        self.pages = Some(view.controls.iter().any(Control::in_page));
        if self.pages == Some(false) {
            return false;
        }
        if known == Some(false) {
            return true;
        }
        let (now, mut lacking) = (hidden(roots, until), Vec::new());
        for window in view.controls.chunk_by(|_, next| next.depth > 0) {
            let Some(page) = window.iter().find(|c| c.in_page()) else { continue };
            let root = el(window[0].id).and_then(|w| roots.iter().position(|r| *r == w));
            let why = root.map_or(Some(UNKNOWN), |at| {
                before.get(at).copied().unwrap_or(Some(UNKNOWN)).or(now.get(at).copied().flatten())
            });
            match (why, root) {
                (None, Some(at)) if el(page.id).is_some_and(|page| is_tried(page, in_safari, until)) => {
                    self.told.push((roots[at].clone(), window.iter().map(|c| c.id).collect()))
                }
                _ => lacking.push((window[0].id, why.or(Some(UNKNOWN)))),
            }
        }
        if !lacking.is_empty() {
            clock::trace("a page isn't told: it isn't drawn");
            let mut left = false;
            view.controls.retain(|c| {
                if c.depth == 0 {
                    left = lacking.iter().any(|(id, _)| *id == c.id);
                }
                !(left && c.in_page())
            });
            view.pageless.retain(|(id, _)| lacking.iter().all(|(other, _)| other != id));
            view.pageless.extend(lacking);
        }
        false
    }

    /// Right before a step: the page it was judged by is still drawn. For a control that is its own window's, else all that were told.
    pub(crate) fn still(&self, c: Option<&Control>, until: Moment) -> Result<(), No> {
        let its = c.and_then(|c| self.told.iter().find(|(_, ids)| ids.contains(&c.id)));
        // One in no such window is in a page that may be old, or in none at all.
        if c.is_some() && its.is_none() {
            return Ok(());
        }
        let all: Vec<El> =
            self.told.iter().filter(|w| its.is_none_or(|its| its.0 == w.0)).map(|w| w.0.clone()).collect();
        if hidden(&all, until).iter().all(Option::is_none) { Ok(()) } else { Err(WENT) }
    }
}

/// The same of the page that this is in, going up to it. Not if it doesn't answer.
fn is_tried(inside: El, in_safari: bool, until: Moment) -> bool {
    let up = |el: &El| el.get("AXParent", until).ok()?.element();
    let is_page = |el: &El| el.get("AXRole", until).is_ok_and(|role| role.text() == "AXWebArea");
    let has = |page: &El, mark| match page.get(mark, until) {
        Ok(_) => Some(true),
        Err(Lost::Nothing) => Some(false),
        Err(_) => None,
    };
    let page = std::iter::successors(Some(inside), up).take(quirks::DEEP).find(is_page);
    let marks = page.and_then(|page| Some((has(&page, CHROMIUM)?, has(&page, WEBKIT)?)));
    marks.is_some_and(|(chromium, webkit)| tried(chromium, webkit, in_safari))
}

/// Why nothing of each of these windows can be seen, if that is so or can't be known.
fn hidden(windows: &[El], until: Moment) -> Vec<Option<&'static str>> {
    if windows.is_empty() {
        return Vec::new();
    }
    let (displays, all) = (windows::displays_on(), windows::from_the_front());
    let one = |window: &El| {
        let minimised = match window.get("AXMinimized", until) {
            Ok(is) => is.flag() == Some(true),
            Err(Lost::Nothing) => false,
            Err(_) => return Some(UNKNOWN),
        };
        match (minimised, displays.is_empty()) {
            (true, true) => return Some(MINIMISED_AND_OFF),
            (true, false) => return Some(MINIMISED),
            (false, true) => return Some(OFF),
            (false, false) => {}
        }
        let (Some(number), Some(all)) = (window.window(), &all) else { return Some(UNKNOWN) };
        let Some(at) = all.iter().position(|w| w.0 == number) else { return Some(NOT) };
        let over: Vec<CGRect> = all[..at].iter().map(|w| w.1).collect();
        let seen = |over: &[CGRect]| displays.iter().any(|d| shows(all[at].1, *d, over));
        if seen(&over) { None } else { Some(if seen(&[]) { COVERED } else { NOT }) }
    };
    windows.iter().map(one).collect()
}

/// Whether a piece of this window that is worth the name lies on the display and under none of the others.
fn shows(window: CGRect, display: CGRect, over: &[CGRect]) -> bool {
    let mut left: Vec<CGRect> = both(window, display).into_iter().collect();
    for o in over {
        left = left.into_iter().flat_map(|piece| without(piece, *o)).collect();
    }
    left.iter().any(|p| p.size.width >= quirks::A_PIECE && p.size.height >= quirks::A_PIECE)
}

fn between(left: f64, top: f64, right: f64, bottom: f64) -> Option<CGRect> {
    let size = CGSize::new(right - left, bottom - top);
    (size.width > 0.0 && size.height > 0.0).then_some(CGRect::new(CGPoint::new(left, top), size))
}

fn ends(r: CGRect) -> (f64, f64, f64, f64) {
    (r.origin.x, r.origin.y, r.origin.x + r.size.width, r.origin.y + r.size.height)
}

fn both(a: CGRect, b: CGRect) -> Option<CGRect> {
    let ((l, t, r, u), (l2, t2, r2, u2)) = (ends(a), ends(b));
    between(l.max(l2), t.max(t2), r.min(r2), u.min(u2))
}

/// What is left of this piece beside another: as wide as it can be on the left and the right, and else above and below.
fn without(piece: CGRect, over: CGRect) -> Vec<CGRect> {
    let Some(gone) = both(piece, over) else { return vec![piece] };
    let ((l, t, r, u), (l2, t2, r2, u2)) = (ends(piece), ends(gone));
    [between(l, t, l2, u), between(r2, t, r, u), between(l2, t, r2, t2), between(l2, u2, r2, u)]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/drawn.rs"]
mod tests;
