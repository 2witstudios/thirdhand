//! The fake desktop with one thing about it that is different.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use hands::fake::Fake;
use hands::*;

/// Does this instead of what it was asked, if there is anything here.
type Instead = Box<dyn Fn(&Fake, Permit, Moment) -> Result<Answer, Trouble> + Send + Sync>;

pub struct Odd {
    pub fake: Arc<Fake>,
    /// Whether it has a clock that goes on during sleep, and what it says the date is.
    pub uptime: bool,
    pub date: Option<u64>,
    /// Whether it can't tell when the clipboard changes, and how often it was asked.
    pub uncounted: Option<AtomicU64>,
    pub act: Instead,
}

impl Odd {
    pub fn new(fake: &Arc<Fake>) -> Odd {
        let act = Box::new(|fake: &Fake, permit, until| fake.act(permit, until));
        Odd { fake: Arc::clone(fake), uptime: true, date: None, uncounted: None, act }
    }
}

impl Hands for Odd {
    fn now(&self) -> Moment {
        self.fake.now()
    }
    fn date(&self) -> u64 {
        self.date.unwrap_or_else(|| self.fake.date())
    }
    fn uptime(&self) -> Option<Duration> {
        self.fake.uptime().filter(|_| self.uptime)
    }
    fn shut(&self) -> Option<&'static str> {
        self.fake.shut()
    }
    fn apps(&self) -> Vec<App> {
        self.fake.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        self.fake.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.fake.read(app, scope, until)
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.fake.menu(app, which, until)
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        (self.act)(&self.fake, permit, until)
    }
    fn clipboard(&self) -> Option<Clipboard> {
        let another = self.uncounted.as_ref().map(|n| n.fetch_add(1, Ordering::SeqCst));
        let clipboard = self.fake.clipboard()?;
        Some(Clipboard { count: another.unwrap_or(clipboard.count), ..clipboard })
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.fake.events(app, until)
    }
    fn person(&self) -> Person {
        self.fake.person()
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.fake.awaits(app, page);
    }
    fn give_back(&self) {
        self.fake.give_back();
    }
}
