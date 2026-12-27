//! Whether the person called an app that comes forward. No system says who did it, and thirdhand listens to no key
//! (`docs/mac.md`). But a click is counted, and the app switcher is a window of the Dock's as large as the screen.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::windows::Lying;
use crate::{clock, lock, touch, windows};

/// For how long what was there before we did something is compared with. Longer than an app takes to come by that.
const COUNTS: Duration = Duration::from_secs(10);

/// The windows there were before we did something to an app, and when.
static BEFORE: Mutex<Option<(Lying, Moment)>> = Mutex::new(None);

/// Something is about to be done that can bring an app forward.
pub(crate) fn before() {
    *lock(&BEFORE) = windows::lying().map(|all| (all, clock::now()));
}

/// How long ago the person did something that called the app that comes forward now. `was` is the one in front until then.
///
/// A click counts, but not one in a window of the app they had in front: they went on working there, and the other came by
/// itself. That holds for a link too, which opens another app: that one goes back once. Looks closer only if we did
/// something just before. Where the click was is taken to be where the pointer is now.
pub(crate) fn since(was: Option<u64>) -> Duration {
    let click = touch::since_click();
    let before = lock(&BEFORE).take_if(|(_, at)| clock::now().since(*at) >= COUNTS);
    drop(before);
    let before = lock(&BEFORE);
    let Some((before, _)) = &*before else { return click };
    if windows::lying().is_some_and(|now| now.of_the_dock > before.of_the_dock) {
        return Duration::ZERO;
    }
    let own = was.is_some() && before.whose(touch::pointer()).and_then(|pid| u64::try_from(pid).ok()) == was;
    if own { Duration::MAX } else { click }
}
