//! Whether the person called an app that comes forward. No system says who did it, and thirdhand listens to no key
//! (`docs/mac.md`). But a click is counted, and the app switcher is a window of the Dock's as large as the screen.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::windows::Lying;
use crate::{clock, lock, touch, windows};

/// For how long what was there is compared with. Longer than an app takes to come by what we did.
const COUNTS: Duration = Duration::from_secs(10);
/// The most lists of windows that are kept.
const MOST: usize = 8;

/// The windows there were lately, and when, the oldest first: before each thing we did to an app, after the front went back
/// and as one opened.
static BEFORE: Mutex<Vec<(Lying, Moment)>> = Mutex::new(Vec::new());

/// Notes which windows there are. Something is about to be done that can bring an app forward, or one has opened.
pub(crate) fn before() {
    let at = clock::now();
    let Some(all) = windows::lying() else { return };
    let mut before = lock(&BEFORE);
    before.retain(|(_, was)| at.since(*was) < COUNTS);
    if before.len() >= MOST {
        before.remove(1);
    }
    before.push((all, at));
}

/// How long ago the person did something that called this app, which comes forward now.
///
/// A click counts only in one of its windows, in the Dock or in the menu bar. Anywhere else they went on with something of
/// their own, and it came by itself. So a link in their own window that opens it doesn't count, and it goes back once.
/// Looks closer only if we did something just before.
pub(crate) fn since(run: u64) -> Duration {
    let (now, click) = (clock::now(), touch::since_click());
    let before = lock(&BEFORE);
    let lately = || before.iter().filter(|(_, at)| now.since(*at) < COUNTS);
    let Some(least) = lately().map(|(all, _)| all.of_the_dock).min() else { return click };
    let Some(lie) = windows::lying() else { return Duration::MAX };
    if lie.of_the_dock > least {
        return Duration::ZERO;
    }
    // As they lay when it was clicked: since then this app has come up, and may lie over what they clicked in.
    let then = lately().filter(|(_, at)| now.since(*at) >= click).next_back().or_else(|| lately().next());
    let at = touch::pointer();
    let its = |all: &Lying| all.whose(at).and_then(|pid| u64::try_from(pid).ok()) == Some(run);
    let its = then.is_some_and(|(all, _)| its(all)) && its(&lie);
    if its || windows::in_the_margin(at) { click } else { Duration::MAX }
}
