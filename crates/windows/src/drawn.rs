//! Whether a browser draws a page now. One that it doesn't draw it goes on telling as it last was, without a word:
//! a button in it can have become another meanwhile. So nothing in such a page is read or used.
//!
//! Chromium puts each page it draws in a window of its own, and hides that while it doesn't: with the display off,
//! covered, or minimised. The page itself is drawn, and told anew, only after that window is shown: a moment, or for as long as its script is busy.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};

use engine::hands::{Action, Moment};
use engine::view::{Control, Role};
use engine::{MINIMISED, MINIMISED_AND_OFF};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING, PowerSettingRegisterNotification,
};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, IsIconic};

use crate::desk::{self, Win, at};
use crate::read::{self, Key, Node, Walk};
use crate::session::Session;
use crate::uia::Element;
use crate::{No, clock, ears, lock, pages, preview, quirks};

const PAGE: &str = "Chrome_RenderWidgetHostHWND";
const OFF: &str = "the display is off, so the browser isn't drawing it";
const NOT: &str = "the browser isn't drawing it";
/// It names no window that it is drawn in, as one that has only just come.
const UNKNOWN: &str = "it can't be told whether the browser is drawing it";
/// Said right before a step. It isn't tried again by itself: what it was judged by may be old.
const WENT: No = No::Cannot(
    "just before this step the browser stopped drawing the page, so what is known of it may be old. Nothing was done. Look again",
);

/// What is heard of the windows that pages are drawn in.
#[derive(Default)]
struct Heard {
    /// The processes that are listened to.
    of: Vec<u32>,
    /// Since when each page's window is shown. One seen for the first time counts from then.
    shown: HashMap<isize, Moment>,
    /// When we last had browsers draw anew. That can hide a window and show it, before a word of it comes.
    anew: Moment,
}

static HEARD: Mutex<Option<Heard>> = Mutex::new(None);

fn heard<T>(with: impl FnOnce(&mut Heard) -> T) -> T {
    with(lock(&HEARD).get_or_insert_default())
}

/// What was known of this process's windows ends here: from now on it is listened to, or no longer.
pub(crate) fn listens(pid: u32, on: bool) {
    heard(|h| {
        h.of.retain(|of| *of != pid);
        h.of.extend(on.then_some(pid));
        h.shown.retain(|w, _| desk::process_of(*w) != pid);
    });
}

/// The system says that a window was shown.
pub(crate) fn came(window: isize, when: Moment) {
    if desk::class(window) == PAGE {
        heard(|h| h.shown.insert(window, when));
    }
}

/// We are about to have browsers draw anew.
pub(crate) fn anew() {
    heard(|h| h.anew = clock::now());
}

/// Since when this page's window is shown, if it is and we would have heard otherwise.
fn since(page: isize) -> Option<Moment> {
    heard(|h| {
        h.shown.retain(|w, _| desk::shown(*w));
        let hears = h.of.contains(&desk::process_of(page));
        let anew = h.anew;
        (hears && desk::shown(page))
            .then(|| *h.shown.entry(page).or_insert_with(clock::now))
            .map(|at| at.max(anew))
    })
}

/// Whether what a page told at this moment was how it is.
pub(crate) fn fault(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

pub(crate) fn told(page: isize, then: Moment) -> bool {
    let draws = if fault("TRIAL_SHOWN") { std::time::Duration::ZERO } else { quirks::DRAWS };
    fault("TRIAL_BLIND") || since(page).is_some_and(|shown| shown + draws <= then)
}

/// Whether a page can be read from now on. One in a process that nobody listens to, as in an app with a browser in it, can
/// have been hidden at any time. So it is watched for as long as drawing takes, each time.
fn draws(page: isize, then: Moment) -> bool {
    if heard(|h| h.of.contains(&desk::process_of(page))) {
        return told(page, then);
    }
    !ears::until(0, quirks::DRAWS, || !desk::shown(page))
}

/// The window that a page is drawn in, going up from one inside it.
fn up(from: isize) -> Option<isize> {
    let around = |w: &isize| desk::parent(*w).filter(|p| p != w);
    std::iter::successors(Some(from).filter(|w| *w != 0), around).take(64).find(|w| desk::class(*w) == PAGE)
}

/// The window of the page that this is in. Nothing if the page isn't Chromium's. One that can't be told is 0, which is never
/// shown: another in the same browser says nothing of this one.
fn of(e: &Element, own: isize, around: isize, top: isize) -> Option<isize> {
    let page = up(own).or_else(|| up(around)).or_else(|| up(e.window_around()));
    // SAFETY: an ordinary call.
    let made_by = || e.ask(|e| unsafe { e.CurrentFrameworkId() }).unwrap_or_default().to_string();
    let chromium = || desk::class(top).starts_with("Chrome_WidgetWin") || made_by() == "Chrome";
    page.or_else(|| chromium().then_some(0))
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
    /// The windows with a page that isn't drawn: what stands for each, and why.
    pub(crate) lacking: Vec<(Key, &'static str)>,
}

impl Drawing {
    pub(crate) fn begins(&mut self, top: isize, first: usize) {
        (self.top, self.began, self.first) = (top, clock::now(), first);
    }

    /// Whether it is worth it to read once more. Which window is a page's is found by reading alone.
    pub(crate) fn back(&self) -> bool {
        let shown = |page: &isize| since(*page).map_or(desk::shown(*page), |_| told(*page, clock::now()));
        self.hidden.iter().all(|(top, page)| {
            if *page != 0 {
                shown(page)
            } else {
                desk::inside(*top).iter().any(|w| desk::class(*w) == PAGE && shown(w))
            }
        })
    }
}

impl Walk {
    /// Whether this page is drawn, and so can be read.
    pub(crate) fn draws(&mut self, e: &Element, node: &mut Node, around: isize) -> bool {
        self.page.get_or_insert_with(|| node.key.clone());
        let (top, began) = (self.drawing.top, self.drawing.began);
        if let Some(page) = of(e, node.window, around, top) {
            if page == 0 {
                eprintln!(
                    "NAMES NO WINDOW own {} around {} top {} shown inside {:?}",
                    desk::class(node.window),
                    desk::class(around),
                    desk::class(top),
                    desk::inside(top)
                        .iter()
                        .filter(|w| desk::class(**w) == PAGE)
                        .map(|w| desk::shown(*w))
                        .collect::<Vec<_>>()
                );
            }
            if page == 0 || !draws(page, began) {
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
        let still = |(_, page, began): &(isize, isize, Moment)| {
            since(*page).map_or(desk::shown(*page), |_| told(*page, *began))
        };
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
        if !self.drawing.hidden.iter().any(|h| h.0 == top) {
            return;
        }
        let named = self.drawing.hidden.iter().any(|h| h.0 == top && h.1 != 0);
        if self.nodes.len() == first {
            let window = Control { role: Role::Window, ..Control::default() };
            let key = (root.number_in_system(), read::sort(root).0);
            self.nodes.push(Node { key, ..read::bare(root, window, top) });
        }
        self.drawing.lacking.push((self.nodes[first].key.clone(), why(top, named)));
    }
}

/// Has the pages drawn that a look found hidden, and says whether it is worth it to look again. Only for the look that a call
/// begins with: a page that comes back tells for a moment what it was, and a step then would go by that.
pub(crate) fn brings_back(pid: u32, windows: &[Win], drawing: &Drawing, until: Moment) -> bool {
    let soon = || ears::until(pid, quirks::REDRAWN.min(clock::left(until)), || drawing.back());
    pages::wake(pid, windows);
    soon() || {
        preview::anew();
        soon()
    }
}

/// Whether every page that was read is drawn since. If not, nothing that is kept of them counts.
pub(crate) fn as_read(read: &[(isize, isize, Moment)]) -> bool {
    read.iter().all(|(_, page, began)| told(*page, *began))
}

/// Right before a step: the pages it was judged by have been drawn all the while. For a control in a page that is its own, and
/// else all that its window shows, or any if that is only a menu. Nothing is brought back here. A list is closed whatever came.
pub(crate) fn before(s: &Session, action: &Action, windows: &[Win]) -> Result<(), No> {
    if matches!(action, Action::Fold(_)) {
        return Ok(());
    }
    if let Some(ms) = std::env::var("TRIAL_PAUSE").ok().and_then(|ms| ms.parse().ok()) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    if fault("TRIAL_ANEW") {
        preview::anew();
        std::thread::sleep(quirks::DRAWS);
        return Ok(());
    }
    let node = action.control().map(|c| c.id).or(s.cursor).and_then(|id| s.nodes.get(&id));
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
    if pages.all(|(_, page, began)| draws(*page, *began)) { Ok(()) } else { Err(WENT) }
}

/// Why the page in this window isn't told. `named`: whether it says which window it is drawn in.
fn why(top: isize, named: bool) -> &'static str {
    // SAFETY: takes a handle; for none it says no.
    let folded = unsafe { IsIconic(at(top)) }.as_bool();
    says(folded, display_off(), named)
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
    if let Some(now) = unsafe { setting.cast::<POWERBROADCAST_SETTING>().as_ref() } {
        DISPLAY.store(now.Data[0], SeqCst);
    }
    0
}

#[cfg(test)]
#[path = "../tests/unit/drawn.rs"]
mod tests;
