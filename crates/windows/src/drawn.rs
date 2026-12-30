//! Whether a browser draws a page now. One that it doesn't draw it goes on telling as it last was, without a word:
//! a button in it can have become another meanwhile. So nothing in such a page is read or used.
//!
//! Chromium puts each page it draws in a window of its own, and hides that while it doesn't: with the display off,
//! covered, or minimised. The page itself is told anew only a while after that window is shown: see `sight`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};

use engine::hands::{Action, Moment};
use engine::view::{Control, Role};
use engine::{COVERED, MINIMISED, MINIMISED_AND_OFF};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING, PowerSettingRegisterNotification,
};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, IsIconic};

use crate::desk::{self, Win, at};
use crate::read::{self, Key, Node, Walk};
use crate::session::Session;
use crate::sight::{self, PAGE};
use crate::uia::{self, Element};
use crate::{No, apps, claim, clock, ears, kinds, pages, preview, quirks};

const OFF: &str = "the display is off, so the browser isn't drawing it";
const NOT: &str = "the browser isn't drawing it";
/// It names no window that it is drawn in, as one that has only just come.
const UNKNOWN: &str = "it can't be told whether the browser is drawing it";
/// Its pages go on being told as they last were too, and nothing it says of them that we know of tells when. Goes once something does.
const FIREFOX: &str = "Firefox, and browsers built on it, don't say whether they are drawing it";
/// Said to whoever kept a control from elsewhere: a look tells none of these.
const FOX: No = No::Cannot(
    "pages in Firefox, and in browsers built on it, aren't used. Nothing was done. Chrome and Edge can be used",
);
/// Said right before a step. It isn't tried again by itself: what it was judged by may be old.
const WENT: No = No::Cannot(
    "just before this step the browser stopped drawing the page, so what is known of it may be old. Nothing was done. Look again",
);

/// Whether this window is Firefox's, or one of a browser built on it.
pub(crate) fn fox(top: isize) -> bool {
    desk::class(desk::root(top)).starts_with("Mozilla")
}

/// What to use instead of an app whose pages are never told. A mail program can have the same windows, and no browser does its work.
pub(crate) fn instead(pid: u32, windows: &[Win]) -> Option<&'static str> {
    (windows.iter().any(|w| fox(w.handle)) && apps::runs(pid, kinds::BROWSERS)).then_some("Chrome or Edge")
}

/// The window that a page is drawn in, going up from one inside it.
fn up(from: isize) -> Option<isize> {
    let around = |w: &isize| desk::parent(*w).filter(|p| p != w);
    std::iter::successors(Some(from).filter(|w| *w != 0), around).take(64).find(|w| desk::class(*w) == PAGE)
}

/// The window that is shown and says that this page is in it. After a link a browser keeps the window of the last page, hidden, for Back.
/// Every window of a tab says that the tab's page is in it, and Chromium takes any of them if it is asked in which the page is:
/// [`GetFragmentRootParentOf`](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/platform/ax_fragment_root_win.cc).
/// If two that are shown say so, one is just going, and none is taken. Nor is one while another there can't be asked: that is no "no".
fn shows(e: &Element, top: isize) -> Option<isize> {
    let page = Some(e.number_in_system()).filter(|n| !n.is_empty())?;
    let holds = |w: isize| (w, inside(w).map(|all| all.contains(&page)));
    let shown = desk::inside(top).into_iter().filter(|w| desk::class(*w) == PAGE && desk::shown(*w));
    // One that went as it was asked holds nothing.
    only(shown.map(holds).filter(|(w, said)| said.is_some() || desk::shown(*w)))
}

/// Whether this window is shown, and in another than the one that is read.
fn apart(page: isize, top: isize) -> bool {
    page != 0 && desk::shown(page) && desk::root(page) != desk::root(top)
}

/// The numbers of what is right inside the window that a page is drawn in. Nothing if that can't be told. Only what is inside was asked for:
/// the window's own element answers nothing, and an error of its would say nothing of the browser.
fn inside(page: isize) -> Option<Vec<Vec<i32>>> {
    let uia = uia::uia().ok()?;
    // SAFETY: ordinary calls, and an index within the bounds; a window that is gone gives an error.
    unsafe {
        let window = uia.api.ElementFromHandleBuildCache(at(page), &uia.first).ok()?;
        let all = match window.GetCachedChildren() {
            // There are none, and that went well.
            Err(e) if e.code().is_ok() => return Some(Vec::new()),
            all => all.ok()?,
        };
        let number = |i| Some(Element::from(all.GetElement(i).ok()?).number_in_system());
        (0..all.Length().ok()?).map(|i| number(i).filter(|n| !n.is_empty())).collect()
    }
}

/// The one of these that says yes, if all have said something and no other does.
fn only(all: impl Iterator<Item = (isize, Option<bool>)>) -> Option<isize> {
    let said: Option<Vec<_>> = all.map(|(w, holds)| Some((w, holds?))).collect();
    let mut yes = said?.into_iter().filter(|w| w.1).map(|w| w.0);
    yes.next().filter(|_| yes.next().is_none())
}

/// Whether Chromium made this. If that can't be told it counts as if it had, and so is judged.
pub(crate) fn chromium(e: &Element) -> bool {
    // SAFETY: an ordinary call.
    !e.ask(|e| unsafe { e.CurrentFrameworkId() }).is_ok_and(|by| by != "Chrome")
}

/// The window of the page that this is in. Nothing if the page isn't Chromium's. One that can't be told is 0, which is never
/// shown: another in the same browser says nothing of this one.
fn of(e: &Element, own: isize, around: isize, top: isize) -> Option<isize> {
    let page = up(own).or_else(|| up(around)).or_else(|| up(e.window_around()));
    let page = page.map(|w| if desk::shown(w) { w } else { shows(e, top).unwrap_or(w) });
    let its = || desk::class(top).starts_with("Chrome_WidgetWin") || chromium(e);
    page.or_else(|| its().then_some(0))
}

/// What a look finds of the pages in the windows it reads.
#[derive(Default)]
pub(crate) struct Drawing {
    /// The window that is being read, since when, and how many controls there were before it.
    top: isize,
    began: Moment,
    first: usize,
    /// The pages that were read: the window each is in, its own, and when reading it began.
    pub(crate) read: Vec<(isize, isize, Moment)>,
    hidden: Vec<(isize, isize)>,
    /// Pages that were left to another window's walk: the window each should be in, and its number. What no walk finds is said at the end.
    left: Vec<(isize, Vec<i32>)>,
    /// The windows of Firefox in which a page was found.
    refused: Vec<isize>,
    /// The windows with a page that isn't drawn: what stands for each, and why.
    pub(crate) lacking: Vec<(Key, &'static str)>,
}

impl Drawing {
    fn leaves(&mut self, window: isize, page: &[i32]) {
        self.finds(page);
        self.left.push((window, page.to_vec()));
    }

    fn finds(&mut self, page: &[i32]) {
        self.left.retain(|l| l.1 != page);
    }

    pub(crate) fn begins(&mut self, top: isize, first: usize) {
        (self.top, self.began, self.first) = (top, clock::now(), first);
    }

    /// The windows that a hidden page may be drawn in. For one that names none, as one that has only just come, it can be any there. One
    /// that names a hidden one can be of the same tab as that, see [`shows`], so any that no other page there has said to be its own.
    fn may_be(&self) -> impl Iterator<Item = Vec<isize>> {
        self.hidden.iter().map(|(top, page)| {
            let others: Vec<_> =
                self.read.iter().map(|r| r.1).chain(self.hidden.iter().map(|h| h.1)).collect();
            let free =
                |w: &isize| desk::class(*w) == PAGE && (*page == 0 || w == page || !others.contains(w));
            desk::inside(*top).into_iter().filter(free).collect()
        })
    }

    /// Whether it is worth it to read once more. Which window is a page's is found by reading alone.
    pub(crate) fn back(&self) -> bool {
        let now = clock::now();
        self.may_be().all(|pages| pages.iter().any(|p| sight::told(*p, now)))
    }

    /// Those that are drawn, and only not for long enough yet.
    pub(crate) fn young(&self) -> Vec<isize> {
        let waits =
            |pages: &Vec<isize>| !pages.is_empty() && !pages.iter().any(|p| sight::told(*p, clock::now()));
        self.may_be().filter(waits).flatten().filter(|p| sight::young(*p)).collect()
    }
}

impl Walk {
    /// Whether this page is drawn, and so can be read.
    pub(crate) fn draws(&mut self, e: &Element, node: &mut Node, around: isize) -> bool {
        self.page.get_or_insert_with(|| node.key.clone());
        let (top, began) = (self.drawing.top, self.drawing.began);
        if fox(top) {
            self.drawing.refused.push(top);
            return false;
        }
        if let Some(page) = of(e, node.window, around, top) {
            // An open list is a window of its own, and says of the page under it that it is in there too. Whose page it is says only the
            // window that has it: here it isn't read, and the walk through that one finds it.
            let its = if apart(page, top) { shows(e, desk::root(top)) } else { Some(page) };
            let Some(page) = its else {
                self.seen.remove(&node.key.0);
                self.drawing
                    .leaves(if claim::owner(top).is_some() { desk::root(page) } else { top }, &node.key.0);
                return false;
            };
            self.drawing.finds(&node.key.0);
            if page == 0 {
                clock::trace("a page names no window that it is drawn in");
            }
            if page == 0 || !sight::told(page, began) {
                self.drawing.hidden.push((top, page));
                return false;
            }
            self.drawing.read.push((top, page, began));
            node.host = page;
        }
        self.busy |= pages::busy(e);
        true
    }

    /// A window was read. If a page in it isn't drawn, or no longer, nothing of its pages is told but that, also if the window has no name.
    pub(crate) fn names_undrawn(&mut self, root: &Element) {
        let (top, first) = (self.drawing.top, self.drawing.first);
        let heard = !self.drawing.read.iter().any(|r| r.0 == top) || sight::caught_up();
        let still = |(_, page, began): &(isize, isize, Moment)| heard && sight::told(*page, *began);
        let went: Vec<_> =
            self.drawing.read.iter().filter(|r| r.0 == top && !still(r)).map(|r| (top, r.1)).collect();
        if !went.is_empty() {
            self.drawing.hidden.extend(went);
            self.drawing.read.retain(|r| r.0 != top);
            let mut at = 0;
            self.nodes.retain(|n| (at += 1, at <= first || !n.control.in_page()).1);
            // Rows and lists that are kept for the next look would be from there as well.
            (self.tables, self.named) = Default::default();
        }
        self.busy |= self.lacks_page(top);
        // At first it may not tell that there is a page yet. Its menus have another class, and mostly no page.
        let refused = self.drawing.refused.contains(&top) || desk::class(top) == "MozillaWindowClass";
        if !refused && !self.drawing.hidden.iter().any(|h| h.0 == top) {
            return;
        }
        if self.nodes.len() == first {
            self.stands_for(root, top);
        }
        self.lacks(refused);
    }

    /// Whether this is a browser's window with a place for a page, and none was found: it is still coming. Another window's page says nothing of that.
    fn lacks_page(&self, top: isize) -> bool {
        let d = &self.drawing;
        let found = d.read.iter().map(|r| r.0).chain(d.hidden.iter().map(|h| h.0)).any(|w| w == top);
        !found
            && desk::class(top).starts_with("Chrome_WidgetWin")
            && claim::owner(top).is_none()
            && desk::inside(top).into_iter().any(|w| desk::class(w) == PAGE)
    }

    /// What stands for a window of which there is nothing else.
    fn stands_for(&mut self, root: &Element, top: isize) {
        let window = Control { role: Role::Window, ..Control::default() };
        let key = (root.number_in_system(), read::sort(root).0);
        self.nodes.push(Node { key, ..read::bare(root, window, top) });
    }

    /// All windows were read. A page that none of them took is said to be missing, in the window it should be in: else that would seem to have none.
    pub(crate) fn ends(mut self) -> Result<Walk, No> {
        for (top, _) in std::mem::take(&mut self.drawing.left) {
            if self.drawing.hidden.iter().any(|h| h.0 == top) {
                continue;
            }
            let there = self.nodes.iter().position(|n| desk::root(n.host) == top);
            (self.drawing.top, self.drawing.first) = (top, there.unwrap_or(self.nodes.len()));
            if there.is_none() {
                match uia::window(top, true) {
                    Ok(root) => self.stands_for(&root, top),
                    Err(_) if desk::shown(top) => return Err(No::Hung),
                    Err(_) => continue,
                }
            }
            self.drawing.hidden.push((top, 0));
            self.lacks(false);
        }
        Ok(self)
    }

    /// Says of the window that was read last why its page isn't told.
    fn lacks(&mut self, refused: bool) {
        let (top, first) = (self.drawing.top, self.drawing.first);
        let named = self.drawing.hidden.iter().any(|h| h.0 == top && h.1 != 0 && !desk::shown(h.1));
        self.drawing
            .lacking
            .push((self.nodes[first].key.clone(), if refused { FIREFOX } else { why(top, named) }));
    }
}

/// Has the pages drawn that a look found hidden, and says whether they are now. Only for the look that a call begins with, and not where
/// it can't help: a minimised window stays as the person left it. Our preview is shown anew only for a page that names its window.
pub(crate) fn brings_back(pid: u32, windows: &[Win], drawing: &Drawing, until: Moment) -> bool {
    let left: Vec<_> = drawing.hidden.iter().filter(|h| !folded(h.0)).copied().collect();
    let drawing = Drawing { hidden: left, read: drawing.read.clone(), ..Drawing::default() };
    let shown = || drawing.may_be().all(|pages| pages.iter().any(|p| desk::shown(*p)));
    if display_off() || shown() {
        return false;
    }
    let soon = || ears::until(pid, quirks::REDRAWN.min(clock::left(until)), shown);
    pages::wake(pid, windows);
    soon()
        || drawing.hidden.iter().any(|(_, page)| *page != 0 && sight::misses(*page)) && {
            preview::anew();
            soon()
        }
}

/// Tells which tab each window shows, and whether a page needn't wait after all, as a link in that tab led to it.
pub(crate) fn led(walk: &Walk) -> bool {
    let tab = |top: isize| {
        let up = |n: &&Node| n.control.role == Role::Tab && n.control.selected && !n.control.in_page();
        let mut up = walk.nodes.iter().filter(up).filter(|n| desk::root(n.host) == top);
        up.next().filter(|_| up.next().is_none()).map(|n| n.key.clone())
    };
    let read = walk.drawing.read.iter().map(|r| (r.0, r.1));
    let all: Vec<_> = read.chain(walk.drawing.hidden.iter().copied()).filter(|p| desk::shown(p.1)).collect();
    all.into_iter().fold(false, |led, (top, page)| sight::shows(top, page, tab(top)) || led)
}

/// Whether every page that was read is drawn since. If not, nothing that is kept of them counts.
pub(crate) fn as_read(read: &[(isize, isize, Moment)]) -> bool {
    read.is_empty() || sight::caught_up() && read.iter().all(|(_, page, began)| sight::told(*page, *began))
}

/// Right before a step: the pages it was judged by have been drawn all the while. For a control in a page that is its own, and
/// else all that its window shows, or any if that is only a menu. Nothing is brought back here. A list is closed whatever came.
pub(crate) fn before(s: &Session, action: &Action, windows: &[Win]) -> Result<(), No> {
    if matches!(action, Action::Fold(_)) {
        return Ok(());
    }
    let node = action.control().map(|c| c.id).or(s.cursor).and_then(|id| s.nodes.get(&id));
    if node.is_some_and(|n| n.control.in_page() && fox(desk::root(n.host))) {
        return Err(FOX);
    }
    let of = |node: &Node| node.of.as_ref().and_then(|k| s.nodes.values().find(|n| n.key == *k));
    let own = node.filter(|n| n.control.in_page()).and_then(|n| up(n.host).or_else(|| up(of(n)?.host)));
    let top = node.map_or_else(|| windows.first().map_or(0, |w| w.handle), |n| desk::root(n.host));
    let its = s.pages.iter().any(|p| p.0 == top);
    let lost = own.is_some_and(|own| s.pages.iter().all(|p| p.1 != own));
    let mut pages = s.pages.iter().filter(|p| own.map_or(!its || p.0 == top, |own| p.1 == own));
    if lost || pages.clone().any(|p| desk::class(p.1) != PAGE) {
        // It went to another page meanwhile.
        return Err(No::Changed);
    }
    let none = pages.clone().next().is_none();
    let still = none || sight::caught_up() && pages.all(|(_, page, began)| sight::told(*page, *began));
    if still { Ok(()) } else { Err(WENT) }
}

/// Why the page in this window isn't told. `named`: whether it says which window it is drawn in, and that is hidden. One that is shown just isn't known for long enough.
fn why(top: isize, named: bool) -> &'static str {
    match says(folded(top), display_off(), named) {
        // Not one on another desktop of the person's.
        NOT if desk::seen(top) => COVERED,
        why => why,
    }
}

pub(crate) fn folded(top: isize) -> bool {
    // SAFETY: takes a handle; for none it says no.
    unsafe { IsIconic(at(top)) }.as_bool()
}

fn says(folded: bool, off: bool, named: bool) -> &'static str {
    match (folded, off) {
        (true, true) => MINIMISED_AND_OFF,
        (true, false) => MINIMISED,
        (false, true) => OFF,
        _ => [UNKNOWN, NOT][usize::from(named)],
    }
}

/// 0 is off, as Windows says it. Nobody has said anything yet at 9.
static DISPLAY: AtomicU8 = AtomicU8::new(9);

pub(crate) fn display_off() -> bool {
    DISPLAY.load(SeqCst) == 0
}

/// Has Windows tell when the display goes off and on. It says at once how it is now.
pub(crate) fn start() {
    let to = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(display), ..Default::default() };
    let mut held = std::ptr::null_mut();
    // SAFETY: the structure is only read during the call, and the function lives as long as the program.
    let _ = unsafe {
        let to = HANDLE((&raw const to).cast_mut().cast());
        PowerSettingRegisterNotification(&GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_CALLBACK, to, &mut held)
    };
}

unsafe extern "system" fn display(_: *const c_void, _: u32, setting: *const c_void) -> u32 {
    // SAFETY: for this setting it is this structure, with a number whose first byte says it.
    if let Some(now) = unsafe { setting.cast::<POWERBROADCAST_SETTING>().as_ref() }
        && DISPLAY.swap(now.Data[0], SeqCst) == 0
    {
        sight::anew();
    }
    0
}

#[cfg(test)]
#[path = "../tests/unit/drawn.rs"]
mod tests;
