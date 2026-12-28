//! The window that asks the person. Only their own hand on a mouse or a keyboard answers it.
//!
//! Every program with the Accessibility permission may click, type, press buttons and move windows in the
//! person's name. So a click or a key counts only if macOS says that no program made it, and if the window
//! has had the focus for a while, uncovered and where it was put. There are no controls inside, so there is
//! nothing for a program to press. What that rests on, and what it can't keep out, is in `docs/mac.md`.
//!
//! It comes up without the focus, so nothing that someone is typing ends up in it. A click into it or
//! [`summon::KEYS`] gives it that.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use engine::hands::Moment;
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::NSOperationQueue;

use crate::{clock, lock};

mod panel;
mod sight;
pub mod summon;
mod words;

/// What became of a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pressed {
    /// Allow it this once.
    Once,
    /// The longer yes. Only if that was offered.
    Longer,
    /// Don't allow it.
    Dont,
    /// None of these, until it was over.
    Nothing,
    /// Nobody saw it: it never had its turn, or couldn't be shown.
    Unseen,
}

/// How long it has to have had the focus before it can be answered, standing as it should. A key or a click may
/// already be on its way as it gets it.
const NOT_YET: Duration = Duration::from_millis(700);
/// How often it looks whether it still stands, and whether it is over.
const LOOK: Duration = Duration::from_millis(50);
/// How long the main thread may take to put it up.
const SHOWN_BY: Duration = Duration::from_secs(5);

/// The answers a window offers, from left to right. The first is what Return and Escape press.
fn offered(longer: Option<&'static str>) -> Vec<(Pressed, &'static str)> {
    let two = [(Pressed::Dont, "Don’t allow"), (Pressed::Once, "Allow once")];
    two.into_iter().chain(longer.map(|name| (Pressed::Longer, name))).collect()
}

/// A key, as far as it matters here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    Return,
    Escape,
    Space,
    Tab { back: bool },
    Other,
}

/// A window's buttons, and what has been done to them.
struct Buttons {
    all: Vec<(Pressed, &'static str, CGRect)>,
    /// The one that Space presses.
    chosen: usize,
    down: Option<usize>,
    /// The button the pointer lay on as they went live. Nobody has aimed at it, so it takes no click until the pointer has
    /// left it. Nothing if that hasn't been looked at yet.
    under: Option<Option<usize>>,
    focused: bool,
    /// Since when it has had the focus and stood as it should, with nobody typing.
    since: Moment,
}

fn inside(r: &CGRect, at: CGPoint) -> bool {
    at.x >= r.origin.x
        && at.x < r.origin.x + r.size.width
        && at.y >= r.origin.y
        && at.y < r.origin.y + r.size.height
}

impl Buttons {
    fn new(all: Vec<(Pressed, &'static str, CGRect)>, now: Moment) -> Buttons {
        Buttons { all, chosen: 0, down: None, under: None, focused: false, since: now }
    }

    fn at(&self, at: CGPoint) -> Option<usize> {
        self.all.iter().position(|(_, _, r)| inside(r, at))
    }

    fn ready(&self, now: Moment) -> bool {
        self.focused && now.since(self.since) > NOT_YET
    }

    /// Whether this one would take a click now.
    fn takes(&self, n: usize, now: Moment) -> bool {
        self.ready(now) && self.under != Some(Some(n))
    }

    /// The focus came or went. It begins at the no again.
    fn focus(&mut self, has: bool, now: Moment) {
        let no = self.all.iter().position(|(answer, ..)| *answer == Pressed::Dont);
        (self.focused, self.chosen) = (has, no.unwrap_or_default());
        self.again(now);
    }

    /// It has to stand for a while again.
    fn again(&mut self, now: Moment) {
        (self.since, self.down, self.under) = (now, None, None);
    }

    /// Where the pointer is now.
    fn pointer(&mut self, at: CGPoint, now: Moment) {
        let on = self.at(at);
        if self.ready(now) && self.under.is_none_or(|under| under.is_some() && under != on) {
            self.under = Some(if self.under.is_none() { on } else { None });
        }
    }

    /// A mouse button went down or up here. `good` is whether the person did it, in plain sight.
    fn mouse(&mut self, down: bool, at: CGPoint, good: bool, now: Moment) -> Option<Pressed> {
        self.pointer(at, now);
        let aimed = |on: &usize| self.under.is_some_and(|under| under != Some(*on));
        let on = self.at(at).filter(|on| good && self.ready(now) && aimed(on));
        if down {
            self.down = on;
            return None;
        }
        let was = self.down.take();
        on.filter(|_| on == was).map(|n| self.all[n].0)
    }

    /// A key went down.
    fn key(&mut self, key: Key, good: bool, now: Moment) -> Option<Pressed> {
        if !good {
            return None;
        }
        let ready = self.ready(now);
        let last = self.all.len() - 1;
        match key {
            Key::Return | Key::Escape => ready.then_some(Pressed::Dont),
            Key::Space => ready.then(|| self.all[self.chosen].0),
            Key::Tab { .. } if !self.focused => None,
            // Nor is a Tab that was meant for where they were typing, or the Space after it would say yes.
            Key::Tab { .. } if !ready => {
                self.again(now);
                None
            }
            Key::Tab { back } => {
                let next = if back { self.chosen.checked_sub(1) } else { Some(self.chosen + 1) };
                self.chosen = next.map_or(last, |n| if n > last { 0 } else { n });
                None
            }
            // Someone was typing when it came up. What they go on to type isn't an answer.
            Key::Other => {
                self.again(now);
                None
            }
        }
    }
}

/// How a question stands between the thread that asks and the main one, which has the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stand {
    /// Not up yet.
    Waits,
    Up,
    Over(Pressed),
}

impl Stand {
    fn is_open(self) -> bool {
        !matches!(self, Stand::Over(_))
    }
}

struct State {
    stand: Stand,
    /// When it was asked for.
    asked: Moment,
    /// Whether the person's focus is in it.
    focused: bool,
    /// What [`tell`]'s first button does. That button is the [`Pressed::Once`] of a window that has this, which it doesn't end by.
    lead: Option<fn()>,
    /// Whether it comes without a sound.
    quiet: bool,
}

type Shared = Arc<(Mutex<State>, Condvar)>;

fn shared(lead: Option<fn()>, quiet: bool) -> Shared {
    let state = State { stand: Stand::Waits, asked: clock::now(), focused: false, lead, quiet };
    Arc::new((Mutex::new(state), Condvar::new()))
}

thread_local! {
    /// The question that this thread asks and that is up, not one that waits for its turn.
    static OWN: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

/// Whether the person's focus is in the question that this thread asks. For `over` in [`confirm`].
pub fn reached() -> bool {
    OWN.with_borrow(|own| own.as_ref().is_some_and(|shared| lock(&shared.0).focused))
}

/// Whether the window that this thread asks for is up. Not while it waits for its turn, nor until the main thread has put it
/// there. For `over` too.
pub fn is_up() -> bool {
    OWN.with_borrow(|own| own.as_ref().is_some_and(|shared| lock(&shared.0).stand == Stand::Up))
}

/// The numbers of those who want the window, in the order they came, and the last number given. The first has the turn.
static LINE: Mutex<(VecDeque<u64>, u64)> = Mutex::new((VecDeque::new(), 0));
/// Rings when someone leaves the line.
static MOVED: Condvar = Condvar::new();

/// Whether another question waits behind this thread's window, which is up. Never to one that waits itself, or it would give way
/// to itself. For `over` too.
pub fn awaited() -> bool {
    is_up() && lock(&LINE).0.len() > 1
}

fn comes_to(shared: &Shared, stand: Stand) {
    let mut now = lock(&shared.0);
    if let (Stand::Over(Pressed::Once), Some(lead), true) = (stand, now.lead, now.stand.is_open()) {
        // It may take a while, and the window goes on meanwhile.
        std::thread::spawn(lead);
        return;
    }
    if now.stand.is_open() {
        now.stand = stand;
    }
    drop(now);
    shared.1.notify_all();
}

/// Has the main thread do something. These are done in the order they are asked for.
fn on_main(what: impl Fn() + Send + 'static) {
    // SAFETY: the block owns all it has, and all of that may be used from any thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&RcBlock::new(what)) };
}

/// Asks the person, and waits until they have answered or `over` is true. How long that is, is for `over` to say: it is asked
/// every now and then on this thread, also while another question is up, and can go by [`reached`]. One question at a time, in the
/// order they came.
/// `longer` is the name of the button for a yes that holds longer, which is there only then. The words say what it means.
///
/// Never from the main thread, which has to be in [`front::turn`](crate::front::turn).
pub fn confirm(heading: &str, words: &str, longer: Option<&'static str>, over: &dyn Fn() -> bool) -> Pressed {
    ask(heading, words, offered(longer), None, false, over)
}

/// Tells the person something, in the same window and by the same rules as [`confirm`]. `lead` is a button that does something,
/// on a thread of its own, each time it is pressed, and leaves the window open. `close` is the last button, which Return and Escape press:
/// that gives [`Pressed::Dont`]. The one before it, `also`, gives [`Pressed::Longer`]. [`Pressed::Once`] is never given. One that comes
/// again is `quiet`: it makes no sound.
pub fn tell(
    heading: &str,
    words: &str,
    lead: Option<(&'static str, fn())>,
    also: Option<&'static str>,
    close: &'static str,
    quiet: bool,
    over: &dyn Fn() -> bool,
) -> Pressed {
    let first = lead.map(|(name, _)| (Pressed::Once, name));
    let also = also.map(|name| (Pressed::Longer, name));
    let offered = first.into_iter().chain(also).chain([(Pressed::Dont, close)]).collect();
    ask(heading, words, offered, lead.map(|(_, does)| does), quiet, over)
}

/// Whether a window is up.
static UP: AtomicBool = AtomicBool::new(false);

/// Has the person see the window that is up, whichever it is, and says whether there is one. That answers nothing and gives it no
/// focus. Unless they are in it already, it has to stand for a while again before it takes an answer.
pub fn forward() -> bool {
    on_main(panel::forward);
    UP.load(SeqCst)
}

/// A place in the line, until it is dropped.
struct Turn(u64);

impl Drop for Turn {
    fn drop(&mut self) {
        OWN.set(None);
        lock(&LINE).0.retain(|n| *n != self.0);
        MOVED.notify_all();
    }
}

/// Waits at the end of the line until it is the first. Nothing if it is over by then: `over` is asked again just before.
fn turn(over: &dyn Fn() -> bool) -> Option<Turn> {
    let mine = {
        let (line, last) = &mut *lock(&LINE);
        *last += 1;
        line.push_back(*last);
        Turn(*last)
    };
    while !over() {
        let line = lock(&LINE);
        if line.0.front() == Some(&mine.0) {
            return Some(mine);
        }
        drop(MOVED.wait_timeout(line, LOOK).unwrap_or_else(PoisonError::into_inner));
    }
    None
}

fn ask(
    heading: &str,
    words: &str,
    offered: Vec<(Pressed, &'static str)>,
    lead: Option<fn()>,
    quiet: bool,
    over: &dyn Fn() -> bool,
) -> Pressed {
    let Some(_turn) = turn(over) else { return Pressed::Unseen };
    let shared = shared(lead, quiet);
    OWN.set(Some(Arc::clone(&shared)));
    let (heading, words, theirs) = (heading.to_owned(), words.to_owned(), Arc::clone(&shared));
    on_main(move || panel::show(&heading, &words, &offered, &theirs));
    let answer = wait(&shared, over);
    // It is over even if it isn't up yet: then it closes as soon as it is.
    comes_to(&shared, Stand::Over(answer));
    on_main(panel::close);
    answer
}

fn wait(shared: &Shared, over: &dyn Fn() -> bool) -> Pressed {
    loop {
        let state = lock(&shared.0);
        match state.stand {
            Stand::Over(answer) => return answer,
            Stand::Waits if clock::now().since(state.asked) > SHOWN_BY => return Pressed::Unseen,
            Stand::Up => on_main(panel::look),
            Stand::Waits => {}
        }
        let state = shared.1.wait_timeout(state, LOOK).unwrap_or_else(PoisonError::into_inner).0;
        let stand = state.stand;
        // `over` may look at the state by `reached`.
        drop(state);
        if stand.is_open() && over() {
            return if stand == Stand::Up { Pressed::Nothing } else { Pressed::Unseen };
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/question.rs"]
mod tests;
