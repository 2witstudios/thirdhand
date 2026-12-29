//! Whether a browser draws a page now. Chromium goes on telling one that it doesn't draw as it last was, without a word: a button in it can
//! have become another meanwhile (measured: covered, minimised and with the display off, run 52437220106). So nothing in such a page is read
//! or used. It counts as drawn only if some of its window can be seen on a display that is on; what can't be known counts as not drawn.

use std::time::Duration;

use engine::hands::{Moment, Trouble};
use engine::view::{Control, Id, Role, View};
use engine::{COVERED, MINIMISED, MINIMISED_AND_OFF};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

use crate::act::No;
use crate::ax::{El, Lost};
use crate::sight::{self, Shown};
use crate::{clock, quirks, windows};

const OFF: &str = "the display is off, so the browser isn't drawing it";
const NOT: &str = "the browser isn't drawing it";
const UNKNOWN: &str = "it can't be told whether the browser is drawing it";
/// A read that has less time than this can't be asked again: the front is lent for it. Then a page that has just come in sight isn't told.
const PATIENT: Duration = Duration::from_secs(1);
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
    /// Each with since when it was in sight.
    told: Vec<(El, Option<Moment>, Vec<Id>)>,
    /// One with a page that has only just come in sight.
    young: Option<El>,
    /// Whether the read that is under way can be asked again.
    patient: bool,
    /// When that read began: what it says of a page can be from then.
    began: Moment,
}

/// Whether pages of this engine in sight were tried, and none was old. No list of browsers, but WebKit was tried in Safari alone.
fn tried(chromium: bool, webkit: bool, in_safari: bool) -> bool {
    chromium != webkit && (chromium || in_safari)
}

impl Drawn {
    /// What keeps the pages of these windows from being drawn, before they are read. Not asked for an app that has shown none.
    /// As long as a page has only just come in sight, the app is said not to answer: then the engine asks again, and hears the person meanwhile.
    pub(crate) fn before(
        &mut self,
        roots: &[El],
        until: Moment,
    ) -> Result<Vec<Option<&'static str>>, Trouble> {
        (self.began, self.patient) = (clock::now(), clock::left(until) >= PATIENT);
        if self.pages == Some(false) {
            return Ok(Vec::new());
        }
        if let Some(w) = self.young.take().filter(|_| self.patient)
            && hidden(std::slice::from_ref(&w), until) == [None]
            && is_young(&w, self.began)
        {
            self.young = Some(w);
            return Err(Trouble::Hung);
        }
        let all = hidden(roots, until);
        // From now on, however long reading takes.
        roots.iter().zip(&all).filter(|(_, why)| why.is_none()).for_each(|(w, _)| {
            since(w);
        });
        Ok(all)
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
    ) -> Result<bool, Trouble> {
        self.told.clear();
        let known = self.pages;
        self.pages = Some(view.controls.iter().any(Control::in_page));
        if self.pages == Some(false) {
            return Ok(false);
        }
        if known == Some(false) {
            return Ok(true);
        }
        let (now, mut lacking) = (hidden(roots, until), Vec::new());
        for window in view.controls.chunk_by(|_, next| next.depth > 0) {
            let Some(page) = page(window) else { continue };
            let root = el(window[0].id).and_then(|w| roots.iter().position(|r| *r == w));
            if let Some(at) = root {
                // One of each page, and before them the one that is gone by.
                let mut each: Vec<&Control> = vec![page];
                for c in window.iter().filter(|c| c.in_page()) {
                    if each[1..].iter().all(|known| known.place != c.place) {
                        each.push(c);
                    }
                }
                tells(each.into_iter().map(|c| el(c.id)).collect(), &roots[at], until);
            }
            let why = root.map_or(Some(UNKNOWN), |at| {
                before.get(at).copied().unwrap_or(Some(UNKNOWN)).or(now.get(at).copied().flatten())
            });
            let way = match root {
                Some(at) if why.is_none() => el(page.id).and_then(|c| way(c, &roots[at], in_safari, until)),
                _ => None,
            };
            match (way, root) {
                (Some(way), Some(at)) => {
                    let root = &roots[at];
                    let tab = in_no_sheet(window).find(|c| !c.in_page() && c.role == Role::Tab && c.selected);
                    if let Some(number) = root.window() {
                        sight::shows(number, Shown { tab: tab.and_then(|tab| el(tab.id)), way });
                    }
                    if !is_young(root, self.began) {
                        self.told.push((root.clone(), since(root), window.iter().map(|c| c.id).collect()));
                    } else if self.patient {
                        self.young = Some(root.clone());
                        return Err(Trouble::Hung);
                    } else {
                        lacking.push((window[0].id, Some(UNKNOWN)));
                    }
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
        Ok(false)
    }

    /// Right before a step: the page it was judged by is still drawn. For a control that is its own window's, else all that were told.
    /// Gives the window it is in, if it is one with a page.
    pub(crate) fn still(&self, c: Option<&Control>, until: Moment) -> Result<Option<i64>, No> {
        let its = c.and_then(|c| self.told.iter().find(|(.., ids)| ids.contains(&c.id)));
        // One in no such window is in a page that may be old, or in none at all.
        if c.is_some() && its.is_none() {
            return Ok(None);
        }
        let all = || self.told.iter().filter(|w| its.is_none_or(|its| its.0 == w.0));
        let seen = hidden(&all().map(|w| w.0.clone()).collect::<Vec<_>>(), until).iter().all(Option::is_none);
        // One that was covered since the look isn't as it was told either, though it is in sight again.
        let same = seen && all().all(|(w, was, _)| since(w) == *was);
        if same { Ok(its.and_then(|its| its.0.window())) } else { Err(WENT) }
    }
}

/// What is in this window and in no sheet or dialog over it. The window for files shows a preview of the file, which may be a page too [guess].
fn in_no_sheet(window: &[Control]) -> impl Iterator<Item = &Control> {
    let mut sheet: Option<u8> = None;
    window.iter().filter(move |c| {
        sheet = sheet.filter(|depth| c.depth > *depth);
        if sheet.is_none() && c.depth > 0 && c.role == Role::Dialog && !c.in_page() && !clock::old() {
            sheet = Some(c.depth);
        }
        sheet.is_none()
    })
}

/// Something in the page that this window shows, and in one that a sheet shows only if it has no other.
fn page(window: &[Control]) -> Option<&Control> {
    in_no_sheet(window).chain(window).find(|c| c.in_page())
}

/// Trial only: which page is gone by, then every page there is in the order they are told, and each step down to them. Said when it changes.
fn tells(pages: Vec<Option<El>>, window: &El, until: Moment) {
    static SAID: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let text = |el: &El, name| el.get(name, until).map_or_else(|e| format!("{e:?}"), |v| v.text());
    let up = |el: &El| if el == window { None } else { el.get("AXParent", until).ok()?.element() };
    let one = |inside: Option<El>| {
        let mut way: Vec<El> = std::iter::successors(inside, up).take(quirks::DEEP).collect();
        way.reverse();
        let steps: Vec<String> = way
            .windows(2)
            .map(|two| {
                let has = two[0].get("AXChildren", until).map(|all| all.elements().contains(&two[1]));
                let (role, id) = (text(&two[1], "AXRole"), text(&two[1], "AXIdentifier"));
                format!("{role} {id:?} in window {:?}, among its parent's children {has:?}", two[1].window())
            })
            .collect();
        let page = way.iter().find(|el| text(el, "AXRole") == "AXWebArea");
        let page = page.map(|el| (text(el, "AXURL"), text(el, "AXDescription"), text(el, "AXTitle")));
        format!("  page {page:?}, reaches the window {}, steps {steps:?}", way.first() == Some(window))
    };
    let now = pages.into_iter().map(one).collect::<Vec<_>>().join("\n");
    let mut said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *said != now {
        let (old, window) = (clock::old(), window.window());
        clock::trace(&format!(
            "PAGES of {window:?}, as before the mend {old}, first the one that is gone by:\n{now}"
        ));
        *said = now;
    }
}

/// From this window down to the outermost page that this is in, if pages of its engine were tried. Not if something on the way doesn't answer.
fn way(inside: El, window: &El, in_safari: bool, until: Moment) -> Option<Vec<El>> {
    let up = |el: &El| if el == window { None } else { el.get("AXParent", until).ok()?.element() };
    let is_page = |el: &El| el.get("AXRole", until).is_ok_and(|role| role.text() == "AXWebArea");
    let has = |page: &El, mark| match page.get(mark, until) {
        Ok(_) => Some(true),
        Err(Lost::Nothing) => Some(false),
        Err(_) => None,
    };
    let mut way: Vec<El> = std::iter::successors(Some(inside), up).take(quirks::DEEP).collect();
    let page = way.iter().find(|el| is_page(el))?;
    let is_tried = tried(has(page, CHROMIUM)?, has(page, WEBKIT)?, in_safari);
    way.drain(..way.iter().rposition(is_page)?);
    way.reverse();
    (is_tried && way.first() == Some(window)).then_some(way)
}

/// Since when this window, which can be seen, has been in sight without a break.
fn since(window: &El) -> Option<Moment> {
    window.window().map(sight::since)
}

/// Whether that wasn't long enough before a read that began then.
fn is_young(window: &El, began: Moment) -> bool {
    since(window).is_none_or(|since| began.since(since) < sight::LONG)
}

/// What can be seen of which window.
pub(crate) struct Screen {
    displays: Vec<CGRect>,
    /// Then nothing is drawn for anybody, whatever lies over it.
    locked: bool,
    all: Option<Vec<(i64, CGRect)>>,
}

impl Screen {
    pub(crate) fn now() -> Screen {
        Screen { displays: windows::displays_on(), locked: quirks::locked(), all: windows::from_the_front() }
    }

    /// Why nothing of this one can be seen, by the window server's number.
    pub(crate) fn why(&self, window: i64) -> Option<&'static str> {
        if self.displays.is_empty() {
            return Some(OFF);
        }
        if self.locked {
            return Some(NOT);
        }
        let Some(all) = &self.all else { return Some(UNKNOWN) };
        let Some(at) = all.iter().position(|w| w.0 == window) else { return Some(NOT) };
        let over: Vec<CGRect> = all[..at].iter().map(|w| w.1).collect();
        let seen = |over: &[CGRect]| self.displays.iter().any(|d| shows(all[at].1, *d, over));
        if seen(&over) { None } else { Some(if seen(&[]) { COVERED } else { NOT }) }
    }
}

/// Why nothing of each of these windows can be seen, if that is so or can't be known.
fn hidden(windows: &[El], until: Moment) -> Vec<Option<&'static str>> {
    if windows.is_empty() {
        return Vec::new();
    }
    let screen = Screen::now();
    let one = |window: &El| {
        let minimised = match window.get("AXMinimized", until) {
            Ok(is) => is.flag() == Some(true),
            Err(Lost::Nothing) => false,
            Err(_) => return Some(UNKNOWN),
        };
        if minimised {
            return Some(if screen.displays.is_empty() { MINIMISED_AND_OFF } else { MINIMISED });
        }
        let Some(number) = window.window() else { return Some(UNKNOWN) };
        let why = screen.why(number);
        why.inspect(|_| sight::broke(number))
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
