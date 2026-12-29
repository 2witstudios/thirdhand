//! Whether a browser draws a page now. One that it doesn't draw it goes on telling as it last was, without a word:
//! a button in it can have become another meanwhile. So nothing in such a page is read or used.
//!
//! Chromium puts each page it draws in a window of its own, and hides that while it doesn't: with the display off,
//! covered, or minimised. The page itself is drawn, and told anew, a moment after that window is shown.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};

use engine::hands::{Action, Moment};
use engine::view::{Control, Role};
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
const FOLDED: &str = "its window is minimised, so the browser isn't drawing it";
const NOT: &str = "the browser isn't drawing it";

/// Since when each page's window is shown, as far as we know. One seen for the first time counts from then.
static SHOWN: Mutex<Option<HashMap<isize, Moment>>> = Mutex::new(None);

/// The system says that a window was shown.
pub(crate) fn came(window: isize, when: Moment) {
    if desk::class(window) == PAGE {
        lock(&SHOWN).get_or_insert_default().insert(window, when);
    }
}

/// Since when this page's window is shown. Nothing if it isn't.
fn since(page: isize) -> Option<Moment> {
    let mut held = lock(&SHOWN);
    let all = held.get_or_insert_default();
    all.retain(|w, _| desk::shown(*w));
    desk::shown(page).then(|| *all.entry(page).or_insert_with(clock::now))
}

/// Whether what a page told at this moment was how it is.
pub(crate) fn told(page: isize, then: Moment) -> bool {
    // Only for the trial: without looking at all, and without the wait.
    if std::env::var_os("TRIAL_BLIND").is_some() {
        return true;
    }
    let draws = if std::env::var_os("TRIAL_SHOWN").is_some() { std::time::Duration::ZERO } else { quirks::DRAWS };
    since(page).is_some_and(|shown| shown + draws <= then)
}

/// The window of a page: its own, the one it is in, or the only one shown in the browser's. Nothing if the page isn't
/// Chromium's. One that can't be told is 0, which is never shown.
pub(crate) fn of(own: isize, around: isize, top: isize) -> Option<isize> {
    if let Some(page) = [own, around].into_iter().find(|w| desk::class(*w) == PAGE) {
        return Some(page);
    }
    let only = || if let [page] = shown_in(top)[..] { page } else { 0 };
    desk::class(top).starts_with("Chrome_WidgetWin").then(only)
}

/// The pages that a browser's window shows, or 0 if it shows none. Those of its other tabs are hidden.
fn shown_in(top: isize) -> Vec<isize> {
    let mut pages = desk::inside(top);
    pages.retain(|w| desk::class(*w) == PAGE && desk::shown(*w));
    if pages.is_empty() { vec![0] } else { pages }
}

/// What a look finds of the pages in the windows it reads.
#[derive(Default)]
pub(crate) struct Drawing {
    /// The window that is being read, since when, and how many controls there were before it.
    top: isize,
    began: Moment,
    first: usize,
    hidden: Vec<isize>,
    /// The windows with a page that isn't drawn: what stands for each, the window, and why.
    pub(crate) lacking: Vec<(Key, isize, &'static str)>,
}

impl Drawing {
    pub(crate) fn begins(&mut self, top: isize, first: usize) {
        (self.top, self.began, self.first) = (top, clock::now(), first);
    }

    /// Whether the pages are drawn that weren't.
    pub(crate) fn back(&self) -> bool {
        self.lacking.iter().all(|(_, top, _)| shown_in(*top).iter().all(|page| told(*page, clock::now())))
    }
}

impl Walk {
    /// Whether this page is drawn, and so can be read.
    pub(crate) fn draws(&mut self, e: &Element, node: &mut Node, around: isize) -> bool {
        self.page.get_or_insert_with(|| node.key.clone());
        if let Some(page) = of(node.window, around, self.drawing.top) {
            if !told(page, self.drawing.began) {
                self.drawing.hidden.push(self.drawing.top);
                return false;
            }
            node.host = page;
        }
        self.busy |= pages::busy(e);
        true
    }

    /// The window of a page that isn't drawn is told by itself, also if it has no name.
    pub(crate) fn names_undrawn(&mut self, root: &Element) {
        let (top, first) = (self.drawing.top, self.drawing.first);
        if !self.drawing.hidden.contains(&top) {
            return;
        }
        if self.nodes.len() == first {
            let window = Control { role: Role::Window, ..Control::default() };
            let key = (root.number_in_system(), read::sort(root).0);
            self.nodes.push(Node { key, ..read::bare(root, window, top) });
        }
        self.drawing.lacking.push((self.nodes[first].key.clone(), top, why(top)));
    }
}

/// Sees to it that pages are drawn, until `ready` finds that they are. If they don't come, why.
pub(crate) fn ready(pid: u32, windows: &[Win], until: Moment, ready: impl Fn() -> bool) -> Result<(), No> {
    if ready() {
        return Ok(());
    }
    pages::wake(pid, windows);
    let soon = || ears::until(pid, quirks::REDRAWN.min(clock::left(until)), &ready);
    if soon() {
        return Ok(());
    }
    preview::anew();
    if soon() { Ok(()) } else { Err(No::Cannot(why(0))) }
}

/// Right before a step: the page it is done in is drawn, and what is known of it now is how it is. A list is closed
/// whatever came. Keys and commands without a control go to the first window.
pub(crate) fn before(s: &Session, action: &Action, windows: &[Win], until: Moment) -> Result<(), No> {
    if matches!(action, Action::Fold(_)) {
        return Ok(());
    }
    let on = action.control().map(|c| c.id).or(s.cursor);
    let pages: Vec<isize> = match on.and_then(|id| s.nodes.get(&id)) {
        Some(node) if node.control.in_page() => vec![node.host],
        Some(_) => return Ok(()),
        None => {
            let first = windows.first().filter(|w| w.class.starts_with("Chrome_WidgetWin"));
            first.map(|w| shown_in(w.handle)).unwrap_or_default()
        }
    };
    // One that closed meanwhile is found to be gone by the step itself.
    let judged = |page: &isize| *page == 0 || desk::class(*page) == PAGE;
    let pages: Vec<isize> = pages.into_iter().filter(judged).collect();
    ready(s.pid, windows, until, || pages.iter().all(|page| told(*page, clock::now())))
}

/// Why the page in this window isn't drawn.
pub(crate) fn why(top: isize) -> &'static str {
    // SAFETY: takes a handle; for none it says no.
    let folded = unsafe { IsIconic(at(top)) }.as_bool();
    if display_off() {
        OFF
    } else if folded {
        FOLDED
    } else {
        NOT
    }
}

/// 0 is off, as Windows says it. Nobody has said anything yet at 9.
static DISPLAY: AtomicU8 = AtomicU8::new(9);

fn display_off() -> bool {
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
