//! Since when a browser's window has been in sight without a break. A page that has just come back is told as it was before for as long as its
//! script is busy, and a button in it was another one in 160 of 160 presses (run 52437220106). So it counts only after [`LONG`].

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::ax::{El, Lost, Value};
use crate::drawn::Screen;
use crate::{clock, lock, pool, touch};

/// How long a window has to have been in sight for its page to be told. A script that is busy for longer is a known limit.
pub(crate) const LONG: Duration = Duration::from_secs(3);
/// How often it is looked at in between. Chromium goes on drawing until it has been covered for 1 s, by its source.
const EVERY: Duration = Duration::from_millis(250);
/// After a longer pause than this, as in sleep or on a busy computer, nobody knows what was.
const GAP: Duration = Duration::from_millis(800);
/// How long nobody has to have asked for the looking to end. Whoever comes back later waits once more.
const IDLE: Duration = Duration::from_secs(60);
/// How long after a step of the agent's a change of page counts as its own, and how long before it the person has to have touched nothing: a
/// Back of theirs can take a moment to come [guess].
const OWN: Duration = Duration::from_secs(2);
/// So many pages are remembered, over all windows [guess].
const PAGES: usize = 500;
/// How long a browser has to say whether a tab is still the one it shows.
const ANSWER: Duration = Duration::from_millis(200);

static SIGHT: Mutex<Sight> = Mutex::new(Sight {
    windows: Vec::new(),
    tabs: Vec::new(),
    pages: Vec::new(),
    claim: None,
    looked: None,
    awake: None,
    wanted: None,
});

/// What a window shows, as far as a read could tell. Another tab or page was hidden until it came, though the window wasn't. A browser can
/// also keep the page that is left, by a link or by Back, and bring it back as it was.
#[derive(Clone)]
pub(crate) struct Shown {
    /// The tab, if the browser tells one.
    pub(crate) tab: Option<El>,
    /// From the window down to its page, the outermost: a frame in it can load by itself.
    pub(crate) way: Vec<El>,
}

impl PartialEq for Shown {
    fn eq(&self, other: &Shown) -> bool {
        self.tab == other.tab && self.way.last() == other.way.last()
    }
}

/// The agent has just clicked in this page, or pressed Return: the next page in this tab comes by that, and nobody has to wait for it.
struct Claim {
    window: i64,
    was: Shown,
    /// Since when the window was in sight.
    since: Moment,
    at: Moment,
}

struct Sight {
    /// Those in sight, by the window server's number, and since when.
    windows: Vec<(i64, Moment)>,
    /// When that was last known of each.
    tabs: Vec<(i64, Shown, Moment)>,
    /// Those that were shown. One that comes again was kept as it was, whoever brought it back.
    pages: Vec<El>,
    claim: Option<Claim>,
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

    /// Whether a window that is in sight since then can be waited for without a read that began at `began`. Not if it isn't known what it shows, as
    /// after the browser was silent: the read that notes that begins the time anew, so waiting before it would only be waiting twice.
    fn waits(&self, window: i64, since: Moment, began: Moment) -> bool {
        began.since(since) < LONG && self.tabs.iter().any(|(known, ..)| *known == window)
    }

    /// A step is about to be sent, by any agent. `window`: the one whose page it can lead away from, if it is such a step.
    fn steps(&mut self, window: Option<i64>, now: Moment) {
        let was = self.tabs.iter().find(|(known, ..)| Some(*known) == window).map(|(_, was, _)| was.clone());
        let since = self.windows.iter().find(|(known, _)| Some(*known) == window);
        self.claim = was.zip(since).map(|(was, &(window, since))| Claim { window, was, since, at: now });
    }

    /// What a read has seen of the tabs of a window. Another one than was known: its page has only just come. `idle`: since when the person has
    /// touched nothing.
    fn shows(&mut self, window: i64, shown: Shown, now: Moment, idle: Duration) {
        let known = self.tabs.iter().position(|(known, ..)| *known == window);
        if let Some((_, _, at)) = known.map(|at| &mut self.tabs[at]).filter(|(_, was, _)| *was == shown) {
            *at = now;
            return;
        }
        known.map(|at| self.tabs.swap_remove(at));
        let page = shown.way.last().filter(|page| !self.pages.contains(page)).cloned();
        let own = self.claim.take_if(|c| c.window == window).filter(|c| {
            let past = now.since(c.at);
            page.is_some() && c.was.tab == shown.tab && past <= OWN && idle >= past + OWN
        });
        self.broke(window);
        self.windows.extend(own.map(|c| (window, c.since)));
        self.pages.extend(page);
        self.pages.drain(..self.pages.len().saturating_sub(PAGES));
        self.tabs.push((window, shown, now));
    }

    /// What the browser said since: whether this tab and this page are still shown, each nothing if it didn't answer.
    fn heard(&mut self, window: i64, shown: &Shown, is: [Option<bool>; 2], now: Moment) {
        let Some(at) = self.tabs.iter().position(|(w, s, _)| *w == window && s == shown) else { return };
        if is == [Some(true); 2] {
            self.tabs[at].2 = now;
        } else if is.contains(&Some(false)) || now.since(self.tabs[at].2) > GAP {
            self.tabs.swap_remove(at);
            // Another page is there, and a read has to say which. The claim is for that one, unless the tab was away.
            let claim = self.claim.take().filter(|_| is == [Some(true), Some(false)]);
            self.broke(window);
            self.claim = claim;
        }
    }

    /// Whether the last look was too long ago, by either clock. One that can't be read counts as too long ago too.
    fn behind(&self, now: Moment, awake: Option<Duration>) -> bool {
        let slept = self.awake.zip(awake).is_none_or(|(last, now)| now.saturating_sub(last) > GAP);
        slept || self.looked.is_none_or(|last| now.since(last) > GAP)
    }

    fn broke(&mut self, window: i64) {
        self.windows.retain(|(known, _)| *known != window);
        self.claim.take_if(|c| c.window == window);
    }

    /// One that isn't in sight begins anew when it is asked about again. False once it is over.
    fn looks(&mut self, now: Moment, awake: Option<Duration>, in_sight: impl Fn(i64) -> bool) -> bool {
        let known = !self.behind(now, awake);
        self.awake = awake;
        self.windows.retain(|(window, _)| known && in_sight(*window));
        self.claim.take_if(|c| !known || !in_sight(c.window));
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
                    for (window, shown, _) in tabs {
                        all.spawn(move || {
                            let is = pool(|| is_shown(&shown));
                            lock(&SIGHT).heard(window, &shown, is, clock::now());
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

/// Whether its page has only just come in sight, and it is known which one that is.
pub(crate) fn waits(window: i64, began: Moment) -> bool {
    let since = since(window);
    lock(&SIGHT).waits(window, since, began)
}

/// It was seen not to be, between two looks.
pub(crate) fn broke(window: i64) {
    lock(&SIGHT).broke(window);
}

/// A read found that the window shows this.
pub(crate) fn shows(window: i64, shown: Shown) {
    lock(&SIGHT).shows(window, shown, clock::now(), touch::unmoved());
}

pub(crate) fn steps(window: Option<i64>) {
    lock(&SIGHT).steps(window, clock::now());
}

/// The tab by the same two answers as a read goes by, and the page by each step of the way to it. Nothing if the browser doesn't say.
fn is_shown(shown: &Shown) -> [Option<bool>; 2] {
    let until = clock::now() + ANSWER;
    let says = |el: &El, name, right: &dyn Fn(Value) -> bool| match el.get(name, until) {
        Ok(value) => Some(right(value)),
        Err(Lost::Late | Lost::Refused) => None,
        Err(_) => Some(false),
    };
    let on = |value: Value| value.flag() == Some(true) || value.text() == "1";
    let tab = |tab: &El| Some(says(tab, "AXValue", &on)? || says(tab, "AXSelected", &on)?);
    let mut way = shown.way.windows(2);
    let on_its_way = |step: &[El]| says(&step[0], "AXChildren", &|all| all.elements().contains(&step[1]));
    let page = way.find_map(|step| Some(on_its_way(step)).filter(|is| *is != Some(true)));
    [shown.tab.as_ref().map_or(Some(true), tab), page.unwrap_or(Some(true))]
}

#[cfg(test)]
#[path = "../tests/unit/in_sight.rs"]
mod tests;
