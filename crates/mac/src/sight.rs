//! Since when a browser's window has been in sight without a break. A page that has just come back is told as it was before for as long as its
//! script is busy, and a button in it was another one in 160 of 160 presses (run 52437220106). So it counts only after [`LONG`].

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::drawn::Screen;
use crate::{clock, lock, pool};

/// How long a window has to have been in sight for its page to be told. A script that is busy for longer is a known limit.
pub(crate) const LONG: Duration = Duration::from_secs(3);
/// How often it is looked at in between. Chromium goes on drawing until it has been covered for 1 s, by its source.
const EVERY: Duration = Duration::from_millis(250);
/// After a longer pause than this, as in sleep, nobody knows what was.
const GAP: Duration = Duration::from_secs(1);
/// How long nobody has to have asked for the looking to end. Whoever comes back later waits once more.
const IDLE: Duration = Duration::from_secs(60);

static SIGHT: Mutex<Sight> = Mutex::new(Sight { windows: Vec::new(), looked: None, wanted: None });

struct Sight {
    /// Those in sight, by the window server's number, and since when.
    windows: Vec<(i64, Moment)>,
    /// When it last was looked at. Nothing while nobody looks.
    looked: Option<Moment>,
    wanted: Option<Moment>,
}

impl Sight {
    fn since(&mut self, window: i64, now: Moment) -> Moment {
        self.wanted = Some(now);
        if let Some((_, since)) = self.windows.iter().find(|(known, _)| *known == window) {
            return *since;
        }
        self.windows.push((window, now));
        now
    }

    /// One that isn't in sight begins anew when it is asked about again. False once it is over.
    fn looks(&mut self, now: Moment, in_sight: impl Fn(i64) -> bool) -> bool {
        let known = self.looked.is_some_and(|last| now.since(last) <= GAP);
        self.windows.retain(|(window, _)| known && in_sight(*window));
        let goes_on = self.wanted.is_some_and(|at| now.since(at) <= IDLE);
        self.looked = goes_on.then_some(now);
        goes_on
    }
}

/// Since when this window, which is in sight now, has been so.
pub(crate) fn since(window: i64) -> Moment {
    let (now, mut sight) = (clock::now(), lock(&SIGHT));
    if sight.looked.is_none() {
        (sight.windows, sight.looked) = (Vec::new(), Some(now));
        std::thread::spawn(|| {
            let looks = || pool(|| (Screen::now(), clock::now()));
            loop {
                std::thread::park_timeout(EVERY);
                let (screen, now) = looks();
                if !lock(&SIGHT).looks(now, |window| screen.why(window).is_none()) {
                    return;
                }
            }
        });
    }
    sight.since(window, now)
}

/// It was seen not to be, between two looks.
pub(crate) fn broke(window: i64) {
    lock(&SIGHT).windows.retain(|(known, _)| *known != window);
}

#[cfg(test)]
#[path = "../tests/unit/in_sight.rs"]
mod tests;
