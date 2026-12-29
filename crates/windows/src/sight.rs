//! Since when each page of a browser has been drawn without a break. One that has just come back is told as it was before for as long as its
//! script, or the computer, is busy, and a button in it can be another by now. So it counts only after [`LONG`], as on a Mac.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Condvar, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use engine::hands::Moment;
use windows::Win32::UI::Accessibility::{
    IUIAutomationItemContainerPattern, NotifyWinEvent, UIA_ItemContainerPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW,
};

use crate::read::Key;
use crate::{clock, desk, drawn, ears, lock, quirks};

/// How long a page has to have been drawn to be told. A script that is busy for longer is a known limit.
pub(crate) const LONG: Duration = Duration::from_secs(3);
/// When a link leads to another page of the same tab, the window of the one goes as that of the other comes.
const TURN: Duration = Duration::from_millis(100);
/// Chrome and Edge 159. For each link, within a website too, a browser makes a new window, and hides the last page's 9 to 37 ms later: 400
/// links on two systems, run 52479087906. One that was made longer before was made ready ahead, and its page may be old. On a busy computer
/// it takes longer, and then the page waits.
const MADE: Duration = Duration::from_millis(50);
/// What went is kept this long.
const KEPT: Duration = Duration::from_secs(60);
/// The window that Chromium draws a page in.
pub(crate) const PAGE: &str = "Chrome_RenderWidgetHostHWND";

#[derive(Clone, Copy, Debug)]
struct Shown {
    since: Moment,
    gone: Option<Moment>,
    /// When it was made, if that was heard.
    made: Option<Moment>,
    /// Whether it was ever hidden again, or is no more. Its number may be another's then.
    spent: bool,
    /// When it was last seen in sight with nothing in it, and whether it has filled since. What it says then is new.
    bare: Option<Moment>,
    filled: bool,
    /// Whether there is a frame in it. That is told by itself, and can be old in a page that is new.
    framed: bool,
}

impl Shown {
    fn at(since: Moment, gone: Option<Moment>, made: Option<Moment>, spent: bool) -> Shown {
        Shown { since, gone, made, spent, bare: None, filled: false, framed: false }
    }
}

/// What is heard of the windows that pages are drawn in.
#[derive(Default)]
struct Heard {
    /// The processes that are listened to.
    of: Vec<u32>,
    pages: HashMap<isize, Shown>,
    /// Which tab each window showed, and the page in it.
    tabs: HashMap<isize, (Key, isize)>,
    /// Those that our preview was shown anew for, and when.
    missed: HashMap<isize, Moment>,
    /// When everything was last hidden, or may have been, before a word of it comes.
    anew: Moment,
}

static HEARD: Mutex<Option<Heard>> = Mutex::new(None);

fn heard<T>(with: impl FnOnce(&mut Heard) -> T) -> T {
    with(lock(&HEARD).get_or_insert_default())
}

impl Heard {
    /// Since when it is drawn, if it is now. One that is seen for the first time counts from then.
    fn since(&mut self, page: isize, drawn: bool, now: Moment) -> Option<Moment> {
        self.pages.retain(|_, s| s.gone.is_none_or(|at| now.since(at) < KEPT));
        if !drawn {
            self.goes(page, now);
            return None;
        }
        let s = self.pages.entry(page).or_insert(Shown::at(now, None, None, false));
        if s.gone.is_some() {
            *s = Shown::at(now, None, s.made, s.spent);
        }
        Some(s.since.max(self.anew))
    }

    /// This page is in sight, and has nothing in it or not. A browser that has read a page once goes on telling it as it was then. One that has
    /// nothing to tell hasn't read it yet, or not this page, so what comes while it is in sight is how the page is now.
    fn looked(&mut self, page: isize, bare: bool, now: Moment) {
        let anew = self.anew;
        let Some(s) = self.pages.get_mut(&page).filter(|s| s.gone.is_none() && !s.framed) else { return };
        if bare {
            (s.bare, s.filled) = (Some(now), false);
        } else {
            s.filled = s.bare.is_some_and(|at| at > anew);
        }
    }

    /// Whether it was empty in sight, and has filled since, before this moment.
    fn filled(&self, page: isize, then: Moment) -> bool {
        self.pages
            .get(&page)
            .is_some_and(|s| s.filled && s.bare.is_some_and(|at| self.anew < at && at <= then))
    }

    /// A frame was found in it, so it waits.
    fn framed(&mut self, page: isize) {
        self.pages.entry(page).and_modify(|s| (s.bare, s.filled, s.framed) = (None, false, true));
    }

    /// Not drawn yet.
    fn made(&mut self, page: isize, when: Moment) {
        self.pages.insert(page, Shown::at(when, Some(when), Some(when), false));
    }

    fn comes(&mut self, page: isize, when: Moment) {
        let s = self.pages.get(&page).copied();
        let (made, spent) = s.map_or((None, false), |s| (s.made, s.spent));
        self.pages.insert(page, Shown::at(when, None, made, spent));
    }

    fn goes(&mut self, page: isize, when: Moment) {
        let Some(s) = self.pages.get_mut(&page).filter(|s| s.gone.is_none()) else { return };
        (s.gone, s.spent) = (Some(when), true);
    }

    fn ends(&mut self, page: isize, when: Moment) {
        self.goes(page, when);
        self.pages.entry(page).and_modify(|s| s.spent = true);
    }

    /// A window shows this page in this tab. If a link led there from one that was drawn, it is as if it had been in sight all along.
    /// Only one that was made just before the last one went: one that is kept for Back, or was made ready ahead, was hidden, and is as old
    /// as any that was. If two were made then, it can't be told which the link made.
    fn shows(&mut self, window: isize, page: isize, tab: Option<Key>) -> bool {
        let Some(tab) = tab else {
            self.tabs.remove(&window);
            return false;
        };
        let was = self.tabs.insert(window, (tab.clone(), page));
        let Some((_, last)) = was.filter(|(t, last)| *t == tab && *last != page) else { return false };
        let last = self.pages.get(&last).copied();
        let Some(Shown { since, gone: Some(gone), .. }) = last else { return false };
        let just = |s: &Shown| s.made.is_some_and(|made| made <= gone && gone.since(made) <= MADE);
        let one = self.pages.values().filter(|s| just(s)).count() == 1;
        let Some(now) = self.pages.get_mut(&page).filter(|s| just(s)) else { return false };
        let led = one && !now.spent && now.since.since(gone) <= TURN && since < now.since;
        if led {
            now.since = since;
        }
        led
    }
}

/// What was known of this process's windows ends here: from now on it is listened to, or no longer.
pub(crate) fn listens(pid: u32, on: bool) {
    heard(|h| {
        h.of.retain(|of| *of != pid);
        h.of.extend(on.then_some(pid));
        h.pages.retain(|w, _| desk::process_of(*w) != pid);
    });
}

/// The system says that a window was shown, was hidden, or is no more.
pub(crate) fn hears(event: u32, window: isize, when: Moment) {
    match event {
        EVENT_OBJECT_CREATE if desk::class(window) == PAGE => heard(|h| h.made(window, when)),
        EVENT_OBJECT_SHOW if desk::class(window) == PAGE => heard(|h| h.comes(window, when)),
        EVENT_OBJECT_HIDE => heard(|h| h.goes(window, when)),
        EVENT_OBJECT_DESTROY => heard(|h| h.ends(window, when)),
        _ => {}
    }
}

/// An event of our own, from the numbers that Windows leaves to programs. It says nothing but that all before it were heard. Any program
/// can raise it, and Windows tells the thread of the window it is about, not whose it is. So it carries two numbers that nobody can guess.
pub(crate) const WORD: u32 = 0x01D3;
static AWAITED: Mutex<Vec<(i32, i32)>> = Mutex::new(Vec::new());
static CAME: Condvar = Condvar::new();

/// Whether all that has happened to windows until now has been heard. With every processor busy the news can be late, and a page
/// that was hidden and is shown again would count as drawn all along. Windows gives one thread all events in the order they came.
pub(crate) fn caught_up() -> bool {
    static LAST: AtomicU64 = AtomicU64::new(0);
    // Its key is made from the system's chance, once for the program.
    static SECRET: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    let number = SECRET.hash_one(LAST.fetch_add(1, SeqCst));
    let word = ((number >> 32) as i32, number as i32);
    lock(&AWAITED).push(word);
    // SAFETY: a window that is always there, and numbers.
    unsafe { NotifyWinEvent(WORD, desk::all(), word.0, word.1) };
    let waits = |all: &mut Vec<_>| all.contains(&word);
    let (mut all, late) =
        CAME.wait_timeout_while(lock(&AWAITED), quirks::NEWS, waits).unwrap_or_else(PoisonError::into_inner);
    all.retain(|w| *w != word);
    !late.timed_out()
}

/// A word came. It counts only if it is one that is waited for.
pub(crate) fn word(one: i32, other: i32) {
    lock(&AWAITED).retain(|w| *w != (one, other));
    CAME.notify_all();
}

/// Every page may just have been hidden: the display was off, or another desktop was shown.
pub(crate) fn anew() {
    heard(|h| h.anew = clock::now());
}

/// Whether it is worth it to have this page drawn anew. Once in a while, as other covered pages are hidden for a moment by it, and then
/// have to wait again.
pub(crate) fn misses(page: isize) -> bool {
    let now = clock::now();
    heard(|h| {
        let done = h.missed.get(&page).is_some_and(|at| now.since(*at) < KEPT);
        if !done {
            h.missed.insert(page, now);
        }
        !done
    })
}

/// Whether what a page told at this moment was how it is, by what was heard so far: see [`caught_up`]. A process that nobody listened to is listened to from now on: an app with a
/// browser in it has its pages drawn by another.
pub(crate) fn told(page: isize, then: Moment) -> bool {
    let (pid, drawn, now) = (desk::process_of(page), desk::shown(page), clock::now());
    if drawn && !heard(|h| h.of.contains(&pid)) {
        ears::also(pid);
        return false;
    }
    heard(|h| h.since(page, drawn, now).is_some_and(|since| since + LONG <= then || h.filled(page, then)))
}

/// A page that isn't told yet was looked at. One whose process nobody listens to can have been hidden meanwhile.
pub(crate) fn looked(page: isize, bare: bool) {
    if desk::shown(page) && heard(|h| h.of.contains(&desk::process_of(page))) {
        heard(|h| h.looked(page, bare, clock::now()));
    }
}

/// There is a frame in this page.
pub(crate) fn framed(page: isize) {
    heard(|h| h.framed(page));
}

/// Whether it is in sight, not for long enough yet, and nothing is known of what was in it.
fn is_new(page: isize) -> bool {
    young(page) && heard(|h| h.pages.get(&page).is_some_and(|s| s.bare.is_none()))
}

/// Whether this is so by the browser's own word. While it is busy, UI Automation can give its window without what it says of it, and
/// that looks as if there were nothing. So the window has to answer right before and right after, and all of it be quick.
pub(crate) fn sure(page: isize, so: impl FnOnce() -> bool) -> bool {
    let end = clock::now() + quirks::TELLS;
    let answers = || desk::answers(page, end) && !clock::left(end).is_zero();
    let (a, b, c) = (answers(), so(), answers());
    clock::trace(&format!("WHY {page:x}: answers before {a}, so {b}, answers after {c}, with {} ms left", clock::left(end).as_millis()));
    a && b && c
}

/// Whether Chromium says that there is no page in this window yet, or one with nothing in it. By this pattern its own answer is told from
/// what Windows says of any window: [`GetPatternProvider`](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/platform/ax_fragment_root_win.cc).
fn says_nothing(page: isize) -> bool {
    let Some(window) = drawn::inside(page) else { return false };
    // SAFETY: reads what was brought already. Where there are none it gives none, and says that it went well. To ask again would be too late:
    // by the first question the browser begins to tell of its page.
    let none = window.ask(|e| unsafe { e.GetCachedChildren() }).is_err_and(|e| e.code().is_ok());
    let kids = window.kids();
    clock::trace(&format!("WHY {page:x}: the first answer has {} in it ({:?}); asked again it is empty: {}; each one in it: {:?}; its pattern: {}", kids.len(), window.ask(|e| unsafe { e.GetCachedChildren() }).map(|_| ()).map_err(|e| e.code()), drawn::empty(&window), kids.iter().map(drawn::empty).collect::<Vec<_>>(), window.can::<IUIAutomationItemContainerPattern>(UIA_ItemContainerPatternId).is_some()));
    let nothing = none || !kids.is_empty() && kids.iter().all(drawn::empty);
    nothing && window.can::<IUIAutomationItemContainerPattern>(UIA_ItemContainerPatternId).is_some()
}

/// Asks each window here that has only just come whether the browser has anything to tell of the page in it. One that nobody has asked yet
/// has nothing. That is asked before the window around it is read: by that the browser begins to read its pages.
pub(crate) fn asks_new(top: isize) {
    let new = |w: &isize| desk::class(*w) == PAGE && is_new(*w);
    for page in desk::inside(top).into_iter().filter(new) {
        if sure(page, || says_nothing(page)) {
            looked(page, true);
        }
    }
}

/// Whether it is in sight and was empty when last looked at: it may fill, and then needn't wait.
pub(crate) fn may_fill(page: isize) -> bool {
    young(page) && heard(|h| h.pages.get(&page).is_some_and(|s| s.bare.is_some() && !s.filled))
}

/// Whether it is drawn, and only not for long enough yet.
pub(crate) fn young(page: isize) -> bool {
    desk::shown(page) && !told(page, clock::now())
}

/// A window shows this page in this tab. True if it doesn't have to wait after all.
pub(crate) fn shows(window: isize, page: isize, tab: Option<Key>) -> bool {
    heard(|h| h.shows(window, page, tab))
}

/// Waits until none of these is too young any more. False if there is no time for that.
pub(crate) fn ripe(pid: u32, pages: &[isize], until: Moment) -> bool {
    pages.is_empty() || ears::until(pid, clock::left(until), || !pages.iter().any(|p| young(*p)))
}

/// Whether there is time to be asked again. While the front is lent there isn't, and then such a page isn't told.
pub(crate) fn patient(until: Moment) -> bool {
    clock::left(until) >= quirks::PATIENT
}

#[cfg(test)]
#[path = "../tests/unit/sight.rs"]
mod tests;
