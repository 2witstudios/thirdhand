//! The Mac's hands with a watch: how long each read and each step took while the browser had the front, which is lent for a moment only.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use hands::{Answer, App, Clipboard, Event, Hands, Menu, MenuItem, Moment, Permit, Person, Place, Scope};
use hands::{Trouble, View};
use mac_hands::{Mac, clock, front};

pub(crate) struct Timed(pub(crate) Arc<Mac>);

static TOOK: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What there was since the last time this was asked.
pub(crate) fn told() -> Vec<String> {
    std::mem::take(&mut *TOOK.lock().unwrap())
}

impl Timed {
    fn times<T>(&self, run: u64, what: &str, does: impl FnOnce() -> T) -> T {
        let before = front::now().app == Some(run);
        clock::probed();
        let began = clock::now();
        let done = does();
        if before {
            let took = clock::now().since(began);
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            let mut all: Vec<(String, usize, f64)> = Vec::new();
            for (name, took) in clock::probed() {
                match all.iter_mut().find(|(n, ..)| *n == name) {
                    Some(one) => (one.1, one.2) = (one.1 + 1, one.2 + ms(took)),
                    None => all.push((name, 1, ms(took))),
                }
            }
            let all: Vec<_> = all.iter().map(|(name, n, ms)| format!("{name} x{n} {ms:.1}")).collect();
            TOOK.lock().unwrap().push(format!("{what} {:.1} [{}]", ms(took), all.join("; ")));
        }
        done
    }
}

impl Hands for Timed {
    fn now(&self) -> Moment {
        self.0.now()
    }
    fn uptime(&self) -> Option<Duration> {
        self.0.uptime()
    }
    fn shut(&self) -> Option<&'static str> {
        self.0.shut()
    }
    fn apps(&self) -> Vec<App> {
        self.0.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        self.0.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.times(app.run, "read", || self.0.read(app, scope, until))
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.times(app.run, "menu", || self.0.menu(app, which, until))
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        self.times(permit.app().run, "act", || self.0.act(permit, until))
    }
    fn clipboard(&self) -> Option<Clipboard> {
        self.0.clipboard()
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.0.events(app, until)
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.0.awaits(app, page);
    }
    fn person(&self) -> Person {
        self.0.person()
    }
    fn give_back(&self) {
        self.0.give_back();
    }
}
