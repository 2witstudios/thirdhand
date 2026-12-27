//! The platform interface on Windows: reading through UI Automation, and acting the way each toolkit's
//! own apps hear of it.
#![cfg(windows)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hands::{
    Action, Answer, App, Event, Hands, Menu, MenuItem, Moment, Permit, Person, Scope, Trouble, View,
};

mod act;
mod apps;
mod classic;
mod clock;
mod desk;
mod ears;
mod front;
mod keys;
mod kinds;
mod menus;
mod pages;
pub mod person;
pub mod pipe;
mod preview;
pub mod question;
mod quirks;
mod read;
mod session;
mod start_menu;
mod uia;

use session::Session;

/// Why something wasn't done. As [`Trouble`], but without the permit, which stays with whoever has it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum No {
    Gone,
    Changed,
    Disabled,
    Front,
    Hung,
    Cannot(&'static str),
}

impl No {
    fn trouble(self, permit: Permit) -> Trouble {
        if self == No::Front { Trouble::NeedsFront(permit) } else { self.reading() }
    }

    /// Reading never needs the front.
    fn reading(self) -> Trouble {
        match self {
            No::Gone => Trouble::Gone,
            No::Changed => Trouble::Changed,
            No::Disabled => Trouble::Disabled,
            No::Hung => Trouble::Hung,
            No::Front => Trouble::Cannot("it can be read only in front"),
            No::Cannot(why) => Trouble::Cannot(why),
        }
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// This computer's desktop.
#[derive(Default)]
pub struct Windows {
    sessions: Mutex<HashMap<u32, Arc<Mutex<Session>>>>,
}

impl Windows {
    /// Begins to listen to the desktop.
    pub fn new() -> Windows {
        uia::start();
        ears::start();
        Windows::default()
    }

    fn session(&self, app: &App) -> Result<Arc<Mutex<Session>>, No> {
        let pid = u32::try_from(app.run).map_err(|_| No::Gone)?;
        let mut all = lock(&self.sessions);
        if !ears::listen(pid) {
            all.remove(&pid);
            return Err(No::Gone);
        }
        Ok(Arc::clone(all.entry(pid).or_insert_with(|| Arc::new(Mutex::new(Session::new(pid))))))
    }

    fn carry_out(&self, permit: &Permit, until: Moment) -> Result<Answer, No> {
        if let Action::Start(file) = permit.action() {
            return apps::start(permit.app(), file.as_deref());
        }
        let session = self.session(permit.app())?;
        let mut session = lock(&session);
        act::act(&mut session, permit.action(), until)
    }
}

impl Hands for Windows {
    fn now(&self) -> Moment {
        clock::now()
    }

    fn apps(&self) -> Vec<App> {
        apps::running()
    }

    fn find(&self, name: &str) -> Option<App> {
        apps::find(name)
    }

    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        let session = self.session(app).map_err(No::reading)?;
        lock(&session).read(scope, until).map_err(No::reading)
    }

    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        let session = self.session(app).map_err(No::reading)?;
        let windows = lock(&session).windows();
        menus::list(&windows, which, until).map_err(No::reading)
    }

    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        self.carry_out(&permit, until).map_err(|no| no.trouble(permit))
    }

    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        let pid = u32::try_from(app.run).unwrap_or_default();
        ears::listen(pid);
        ears::events(pid, until)
    }

    fn person(&self) -> Person {
        Person { front: desk::front().map(|h| u64::from(desk::owner(h))), idle: ears::idle() }
    }

    fn give_back(&self) {
        front::give_back();
    }
}
