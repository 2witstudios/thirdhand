//! Whether the person is switching apps with Command and Tab. thirdhand listens to no key (`docs/mac.md`), but the app
//! switcher is a window of the Dock's as large as the screen, and which windows there are anybody may ask.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::{clock, lock, windows};

/// For how long what was counted before we did something is compared with. Longer than an app takes to come by that.
const COUNTS: Duration = Duration::from_secs(10);

/// How many such windows the Dock had before we did something to an app, and when. It has some of its own: one on
/// macOS 15.
static BEFORE: Mutex<Option<(usize, Moment)>> = Mutex::new(None);

/// Something is about to be done that can bring an app forward.
pub(crate) fn before() {
    let count = windows::of_the_dock();
    *lock(&BEFORE) = count.map(|count| (count, clock::now()));
}

/// Whether the switcher is on the screen as an app comes forward. Looks only if we did something just before: whose
/// doing it was isn't asked otherwise.
pub(crate) fn is_up() -> bool {
    let before = lock(&BEFORE).filter(|(_, at)| clock::now().since(*at) < COUNTS);
    before.is_some_and(|(count, _)| windows::of_the_dock().is_some_and(|now| now > count))
}
