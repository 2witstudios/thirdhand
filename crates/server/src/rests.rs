//! Questions that go to a chat and can rest there: how many wait, and for how long.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use engine::rules::Whose;

use crate::work::{Running, Work};

/// How long the person has to answer a question, from when it was first asked.
const LONGEST: Duration = Duration::from_secs(8 * 60 * 60);
/// The most that wait on one computer, open or at rest.
const MOST: usize = 32;
const ANOTHER: &str = "Another question of yours is waiting for the person. Wait for that first";
const TOO_MANY: &str = "Too many questions are waiting on this computer";
/// How often it is looked whether an update is over.
const NOTICE: Duration = Duration::from_millis(20);

/// Whose questions wait.
#[derive(Default)]
pub(crate) struct Waiting(Mutex<Vec<Whose>>);

impl Waiting {
    fn all(&self) -> MutexGuard<'_, Vec<Whose>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The place of one question among them, from when it is first asked until it is over.
struct Place<'a> {
    waiting: &'a Waiting,
    whose: Whose,
    /// How long the computer had been on then, by the clock that nobody can set.
    since: Duration,
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.waiting.all().retain(|whose| *whose != self.whose);
    }
}

/// What a call needs for its questions to rest.
pub(crate) struct Rests<'a> {
    waiting: &'a Waiting,
    whose: Whose,
    uptime: &'a dyn Fn() -> Option<Duration>,
    work: &'a Work,
    /// None while one rests, since an update doesn't wait for that.
    running: RefCell<Option<Running<'a>>>,
    place: RefCell<Option<Place<'a>>>,
}

impl<'a> Rests<'a> {
    pub(crate) fn new(
        waiting: &'a Waiting,
        whose: Whose,
        uptime: &'a dyn Fn() -> Option<Duration>,
        (work, running): (&'a Work, Running<'a>),
    ) -> Rests<'a> {
        Rests { waiting, whose, uptime, work, running: Some(running).into(), place: RefCell::default() }
    }

    /// A question is asked, or once more after it was opened. An error is why it can't be.
    pub(crate) fn begins(&self) -> Result<(), &'static str> {
        let mut place = self.place.borrow_mut();
        if place.is_some() {
            return Ok(());
        }
        let mut all = self.waiting.all();
        if all.contains(&self.whose) {
            return Err(ANOTHER);
        }
        if all.len() >= MOST {
            return Err(TOO_MANY);
        }
        all.push(self.whose.clone());
        let since = (self.uptime)().unwrap_or_default();
        *place = Some(Place { waiting: self.waiting, whose: self.whose.clone(), since });
        Ok(())
    }

    /// It is over.
    pub(crate) fn ends(&self) {
        self.place.take();
    }

    /// Nothing is done until it is opened.
    pub(crate) fn pauses(&self) {
        self.running.take();
    }

    /// Whether its time is up.
    pub(crate) fn is_late(&self) -> bool {
        let place = self.place.borrow();
        let on = place.as_ref().zip((self.uptime)()).map(|(place, now)| now.saturating_sub(place.since));
        on.is_none_or(|on| on >= LONGEST)
    }

    /// It is opened. An update that is under way ends this process, or is given up.
    pub(crate) fn goes_on(&self, over: &dyn Fn() -> bool) {
        while self.running.borrow().is_none() && !over() {
            self.running.replace(self.work.begin());
            if self.running.borrow().is_none() {
                std::thread::sleep(NOTICE);
            }
        }
    }
}
