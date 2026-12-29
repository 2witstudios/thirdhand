//! Since when a browser's window has been in sight without a break. A page that has just come back is told as it was before for as long as its
//! script is busy, and a button in it was another one in 160 of 160 presses (run 52437220106). So it counts only after [`LONG`].

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::ax::{El, Lost};
use crate::drawn::Screen;
use crate::{clock, lock, pool};

/// How long a window has to have been in sight for its page to be told. A script that is busy for longer is a known limit.
pub(crate) const LONG: Duration = Duration::from_secs(3);
/// How often it is looked at in between. Chromium goes on drawing until it has been covered for 1 s, by its source.
const EVERY: Duration = Duration::from_millis(250);
/// After a longer pause than this, as in sleep or on a busy computer, nobody knows what was.
const GAP: Duration = Duration::from_millis(800);
/// How long nobody has to have asked for the looking to end. Whoever comes back later waits once more.
const IDLE: Duration = Duration::from_secs(60);
/// How long a browser has to say whether a tab is still the one it shows.
const ANSWER: Duration = Duration::from_millis(200);

static SIGHT: Mutex<Sight> =
    Mutex::new(Sight { windows: Vec::new(), tabs: Vec::new(), looked: None, awake: None, wanted: None });

/// What a window shows, as far as a read could tell. Another one was hidden until it came, though the window wasn't.
#[derive(Clone, PartialEq)]
pub(crate) enum Shown {
    /// It can be asked whether it is still that one.
    Tab(El),
    /// No tab is told, as in full screen without its bar, so it goes by the page itself. After a link that can be another one too.
    Page(El),
    /// There is only one.
    One,
}

struct Sight {
    /// Those in sight, by the window server's number, and since when.
    windows: Vec<(i64, Moment)>,
    /// When that was last known of each.
    tabs: Vec<(i64, Shown, Moment)>,
    /// When it last was looked at. Nothing while nobody looks.
    looked: Option<Moment>,
    /// The same by a clock that goes on while the computer sleeps.
    awake: Option<Duration>,
    wanted: Option<Moment>,
}

impl Sight {
    fn since(&mut self, window: i64, now: Moment, awake: Option<Duration>) -> Moment {
        self.wanted = Some(now);
        // Whoever looks is behind, and may have missed something. Then none counts until it has looked again.
        if self.behind(now, awake) {
            return now;
        }
        if let Some((_, since)) = self.windows.iter().find(|(known, _)| *known == window) {
            return *since;
        }
        self.windows.push((window, now));
        now
    }

    /// What a read has seen of the tabs of a window. Another one than was known: its page has only just come.
    fn shows(&mut self, window: i64, tab: Shown, now: Moment) {
        let known = self.tabs.iter_mut().find(|(known, ..)| *known == window);
        match known {
            Some((_, was, at)) if *was == tab => *at = now,
            Some(entry) => {
                *entry = (window, tab, now);
                self.broke(window);
            }
            None => {
                self.tabs.push((window, tab, now));
                self.broke(window);
            }
        }
    }

    /// What the browser said since: whether this tab is still shown, or nothing if it didn't answer.
    fn heard(&mut self, window: i64, tab: &El, shown: Option<bool>, now: Moment) {
        let Some(at) = self.tabs.iter().position(|(w, t, _)| *w == window && *t == Shown::Tab(tab.clone()))
        else {
            return;
        };
        if shown == Some(true) {
            self.tabs[at].2 = now;
        } else if shown == Some(false) || now.since(self.tabs[at].2) > GAP {
            self.tabs.swap_remove(at);
            self.broke(window);
        }
    }

    /// Whether the last look was too long ago, by either clock. One that can't be read counts as too long ago too.
    fn behind(&self, now: Moment, awake: Option<Duration>) -> bool {
        let slept = self.awake.zip(awake).is_none_or(|(last, now)| now.saturating_sub(last) > GAP);
        slept || self.looked.is_none_or(|last| now.since(last) > GAP)
    }

    fn broke(&mut self, window: i64) {
        self.windows.retain(|(known, _)| *known != window);
    }

    /// One that isn't in sight begins anew when it is asked about again. False once it is over.
    fn looks(&mut self, now: Moment, awake: Option<Duration>, in_sight: impl Fn(i64) -> bool) -> bool {
        let known = !self.behind(now, awake);
        self.awake = awake;
        self.windows.retain(|(window, _)| known && in_sight(*window));
        let goes_on = self.wanted.is_some_and(|at| now.since(at) <= IDLE);
        self.looked = goes_on.then_some(now);
        goes_on
    }
}

/// Since when this window, which is in sight now, has been so.
pub(crate) fn since(window: i64) -> Moment {
    let (now, awake, mut sight) = (clock::now(), clock::uptime(), lock(&SIGHT));
    if sight.looked.is_none() {
        (sight.windows, sight.tabs) = (Vec::new(), Vec::new());
        (sight.looked, sight.awake) = (Some(now), awake);
        std::thread::spawn(|| {
            let looks = || {
                let began = (clock::now(), clock::uptime());
                (pool(Screen::now), began)
            };
            loop {
                std::thread::park_timeout(EVERY);
                let tabs = lock(&SIGHT).tabs.clone();
                // Side by side: a browser that doesn't answer mustn't cost another one its time.
                std::thread::scope(|all| {
                    for (window, tab, _) in tabs {
                        let Shown::Tab(tab) = tab else { continue };
                        all.spawn(move || {
                            let shown = pool(|| is_shown(&tab));
                            lock(&SIGHT).heard(window, &tab, shown, clock::now());
                        });
                    }
                });
                let (screen, (now, awake)) = looks();
                if !lock(&SIGHT).looks(now, awake, |window| screen.why(window).is_none()) {
                    return;
                }
            }
        });
    }
    sight.since(window, now, awake)
}

/// Trial: since when it counts as in sight, without asking for it.
pub(crate) fn kept(window: i64) -> Option<Moment> {
    lock(&SIGHT).windows.iter().find(|(w, _)| *w == window).map(|(_, since)| *since)
}

/// It was seen not to be, between two looks.
pub(crate) fn broke(window: i64) {
    lock(&SIGHT).broke(window);
}

/// A read found that the window shows this.
pub(crate) fn shows(window: i64, shown: Shown) {
    lock(&SIGHT).shows(window, shown, clock::now());
}

/// By the same two answers as a read goes by. Nothing if the browser doesn't say.
fn is_shown(tab: &El) -> Option<bool> {
    let until = clock::now() + ANSWER;
    let says = |name| match tab.get(name, until) {
        Ok(value) => Some(value.flag() == Some(true) || value.text() == "1"),
        Err(Lost::Late | Lost::Refused) => None,
        Err(_) => Some(false),
    };
    Some(says("AXValue")? || says("AXSelected")?)
}

#[cfg(test)]
#[path = "../tests/unit/in_sight.rs"]
mod tests;
