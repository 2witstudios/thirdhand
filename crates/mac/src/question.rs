//! The window that asks the person. Only their own hand on a mouse or a keyboard answers it.
//!
//! Every program with the Accessibility permission may click, type, press buttons and move windows in the
//! person's name. So a click or a key counts only if macOS says that no program made it, and if the window
//! has stood uncovered where it was put for a while. There are no controls inside, so there is nothing for a
//! program to press. What that rests on, and what it can't keep out, is in `docs/mac.md`.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use hands::Moment;
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::NSOperationQueue;

use crate::{clock, lock};

mod panel;
mod sight;

/// What became of a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pressed {
    /// Allow it this once.
    Once,
    /// Allow it until it closes. Only if that was offered.
    UntilItCloses,
    /// Don't allow it.
    Dont,
    /// None of these, until it was over.
    Nothing,
    /// The window couldn't be shown.
    Unseen,
}

/// How long it has to stand before it can be answered. A click may already be on its way as it appears.
const NOT_YET: Duration = Duration::from_millis(700);
/// How often it looks whether it still stands, and whether it is over.
const LOOK: Duration = Duration::from_millis(50);
/// How long the main thread may take to put it up.
const SHOWN_BY: Duration = Duration::from_secs(5);

/// The answers a window offers, from left to right. The first is what Return and Escape press.
fn offered(until_it_closes: bool) -> &'static [(Pressed, &'static str)] {
    use Pressed::{Dont, Once, UntilItCloses};
    if until_it_closes {
        &[(Dont, "Don’t allow"), (Once, "Allow once"), (UntilItCloses, "Allow until it closes")]
    } else {
        &[(Dont, "Don’t allow"), (Once, "Allow")]
    }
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
    /// Since when it has stood as it should, with nobody typing.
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
        Buttons { all, chosen: 0, down: None, since: now }
    }

    fn at(&self, at: CGPoint) -> Option<usize> {
        self.all.iter().position(|(_, _, r)| inside(r, at))
    }

    fn ready(&self, now: Moment) -> bool {
        now.since(self.since) > NOT_YET
    }

    /// It has to stand for a while again.
    fn again(&mut self, now: Moment) {
        (self.since, self.down) = (now, None);
    }

    /// A mouse button went down or up here. `good` is whether the person did it, in plain sight.
    fn mouse(&mut self, down: bool, at: CGPoint, good: bool, now: Moment) -> Option<Pressed> {
        let on = self.at(at).filter(|_| good && self.ready(now));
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

type Shared = Arc<(Mutex<Stand>, Condvar)>;

fn tell(shared: &Shared, stand: Stand) {
    let mut now = lock(&shared.0);
    if !matches!(*now, Stand::Over(_)) {
        *now = stand;
    }
    drop(now);
    shared.1.notify_all();
}

/// Has the main thread do something. These are done in the order they are asked for.
fn on_main(what: impl Fn() + Send + 'static) {
    // SAFETY: the block owns all it has, and all of that may be used from any thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&RcBlock::new(what)) };
}

/// Asks the person, and waits until they have answered or `over` is true. One question at a time.
/// "Allow until it closes" is there only if it is offered.
///
/// Never from the main thread, which has to be in [`front::turn`](crate::front::turn).
pub fn confirm(heading: &str, words: &str, until_it_closes: bool, over: &dyn Fn() -> bool) -> Pressed {
    static TAKEN: Mutex<bool> = Mutex::new(false);
    static FREE: Condvar = Condvar::new();
    struct Turn;
    impl Drop for Turn {
        fn drop(&mut self) {
            *lock(&TAKEN) = false;
            FREE.notify_one();
        }
    }
    let mut taken = lock(&TAKEN);
    while *taken {
        if over() {
            return Pressed::Nothing;
        }
        taken = FREE.wait_timeout(taken, LOOK).unwrap_or_else(PoisonError::into_inner).0;
    }
    *taken = true;
    drop(taken);
    let _turn = Turn;

    let shared: Shared = Arc::new((Mutex::new(Stand::Waits), Condvar::new()));
    let (heading, words, theirs) = (heading.to_owned(), words.to_owned(), Arc::clone(&shared));
    on_main(move || panel::show(&heading, &words, offered(until_it_closes), &theirs));
    let answer = wait(&shared, over);
    // It is over even if it isn't up yet: then it closes as soon as it is.
    tell(&shared, Stand::Over(answer));
    on_main(panel::close);
    answer
}

fn wait(shared: &Shared, over: &dyn Fn() -> bool) -> Pressed {
    let began = clock::now();
    loop {
        let stand = {
            let stand = lock(&shared.0);
            match *stand {
                Stand::Over(answer) => return answer,
                _ => *shared.1.wait_timeout(stand, LOOK).unwrap_or_else(PoisonError::into_inner).0,
            }
        };
        match stand {
            Stand::Over(answer) => return answer,
            _ if over() => return Pressed::Nothing,
            Stand::Waits if clock::now().since(began) > SHOWN_BY => return Pressed::Unseen,
            Stand::Waits => {}
            Stand::Up => on_main(panel::look),
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2_core_foundation::CGSize;

    use super::*;

    const START: Moment = Moment(Duration::from_secs(100));

    fn later(ms: u64) -> Moment {
        START + Duration::from_millis(ms)
    }

    /// Buttons 100 wide, 10 apart.
    fn buttons(until_it_closes: bool) -> Buttons {
        let all = offered(until_it_closes).iter().zip(0u8..).map(|((answer, name), n)| {
            let left = f64::from(n) * 110.0;
            (*answer, *name, CGRect::new(CGPoint::new(left, 0.0), CGSize::new(100.0, 30.0)))
        });
        Buttons::new(all.collect(), START)
    }

    fn click(b: &mut Buttons, x: f64, good: bool, ms: u64) -> Option<Pressed> {
        let at = CGPoint::new(x, 10.0);
        assert_eq!(b.mouse(true, at, good, later(ms)), None, "it is pressed when the button comes up");
        b.mouse(false, at, good, later(ms + 50))
    }

    const KEYS: [Key; 6] =
        [Key::Return, Key::Escape, Key::Space, Key::Tab { back: false }, Key::Tab { back: true }, Key::Other];

    #[test]
    fn until_it_closes_is_there_only_if_it_is_offered() {
        let names = |offer| offered(offer).iter().map(|(_, name)| *name).collect::<Vec<_>>();
        assert_eq!(names(false), ["Don’t allow", "Allow"]);
        assert_eq!(names(true), ["Don’t allow", "Allow once", "Allow until it closes"]);
        assert!(offered(false).iter().all(|(answer, _)| *answer != Pressed::UntilItCloses));
    }

    #[test]
    fn only_its_own_button_gives_that_yes() {
        for offer in [false, true] {
            for x in 0..400u16 {
                let own = offer && (220..320).contains(&x);
                let said = click(&mut buttons(offer), x.into(), true, 1000);
                assert_eq!(said == Some(Pressed::UntilItCloses), own, "{offer} at {x}: {said:?}");
            }
        }
        // By keys: any four of them, in any order. Space has to come while that button is chosen.
        for n in 0..KEYS.len().pow(4) {
            let mut b = buttons(true);
            for place in 0..4u32 {
                let key = KEYS[n / KEYS.len().pow(place) % KEYS.len()];
                let own = key == Key::Space && b.chosen == 2;
                let said = b.key(key, true, later(1000 * (u64::from(place) + 1)));
                assert_eq!(said == Some(Pressed::UntilItCloses), own, "{key:?}: {said:?}");
                if said.is_some() {
                    break;
                }
            }
        }
    }

    #[test]
    fn return_and_escape_are_a_no_whatever_is_chosen() {
        for key in [Key::Return, Key::Escape] {
            for tabs in 0..4 {
                let mut b = buttons(true);
                for _ in 0..tabs {
                    b.key(Key::Tab { back: false }, true, later(900));
                }
                assert_eq!(b.key(key, true, later(1000)), Some(Pressed::Dont));
            }
        }
        // Nothing is chosen but the no until the person chooses.
        assert_eq!(buttons(true).key(Key::Space, true, later(1000)), Some(Pressed::Dont));
    }

    #[test]
    fn what_no_hand_did_does_nothing() {
        let mut b = buttons(true);
        for x in [10.0, 120.0, 230.0] {
            assert_eq!(click(&mut b, x, false, 1000), None);
        }
        for key in KEYS {
            assert_eq!(b.key(key, false, later(1000)), None);
        }
        assert_eq!((b.chosen, b.since), (0, START), "it doesn't choose or delay either");
        // One end by hand isn't enough.
        let on = CGPoint::new(120.0, 10.0);
        for (first, second) in [(true, false), (false, true)] {
            b.mouse(true, on, first, later(1000));
            assert_eq!(b.mouse(false, on, second, later(1050)), None);
        }
    }

    #[test]
    fn a_click_begins_and_ends_on_one_button() {
        let mut b = buttons(true);
        let at = |x| CGPoint::new(x, 10.0);
        for (from, to) in [(10.0, 230.0), (230.0, 120.0), (105.0, 230.0), (230.0, 500.0)] {
            b.mouse(true, at(from), true, later(1000));
            assert_eq!(b.mouse(false, at(to), true, later(1050)), None, "{from} to {to}");
        }
        assert_eq!(b.mouse(false, at(230.0), true, later(1100)), None, "it never went down");
    }

    #[test]
    fn it_has_to_stand_for_a_while_first() {
        let mut b = buttons(true);
        assert_eq!(click(&mut b, 120.0, true, 600), None);
        assert_eq!(b.key(Key::Return, true, later(600)), None);
        // Someone goes on typing.
        assert_eq!(b.key(Key::Other, true, later(1000)), None);
        assert_eq!(b.key(Key::Space, true, later(1600)), None);
        assert_eq!(b.key(Key::Return, true, later(1600)), None);
        assert_eq!(b.key(Key::Return, true, later(1701)), Some(Pressed::Dont));
        // Something moved it between the two ends of a click.
        let on = CGPoint::new(120.0, 10.0);
        b.mouse(true, on, true, later(3000));
        b.again(later(3010));
        assert_eq!(b.mouse(false, on, true, later(3800)), None);
        assert_eq!(click(&mut b, 120.0, true, 3900), Some(Pressed::Once));
    }

    #[test]
    fn the_first_answer_stays() {
        let shared: Shared = Arc::new((Mutex::new(Stand::Waits), Condvar::new()));
        tell(&shared, Stand::Over(Pressed::Dont));
        tell(&shared, Stand::Up);
        tell(&shared, Stand::Over(Pressed::UntilItCloses));
        assert_eq!(wait(&shared, &|| true), Pressed::Dont);
        let shared: Shared = Arc::new((Mutex::new(Stand::Waits), Condvar::new()));
        assert_eq!(wait(&shared, &|| true), Pressed::Nothing);
    }
}
