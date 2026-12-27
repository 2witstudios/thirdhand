//! The platform interface on the Mac: which apps there are, what they show, and who is in front. What it
//! does to them comes next.
#![cfg(target_os = "macos")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hands::{App, Moment, Person, Scope, Trouble, View};

mod apps;
mod ax;
pub mod clock;
pub mod front;
mod kinds;
pub mod question;
pub mod quirks;
mod session;
mod walk;

use session::Session;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// This computer's desktop. [`front::watch`] comes first.
#[derive(Default)]
pub struct Mac {
    sessions: Mutex<HashMap<i32, Arc<Mutex<Session>>>>,
}

impl Mac {
    /// The running apps that have windows.
    pub fn apps(&self) -> Vec<App> {
        apps::all()
    }

    /// The app an agent means by a name, running or installed.
    pub fn find(&self, name: &str) -> Option<App> {
        apps::find(name)
    }

    /// What the app's windows show, by then at the latest.
    pub fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        let pid = i32::try_from(app.run).ok().filter(|p| *p > 0).ok_or(Trouble::Gone)?;
        if !front::runs(pid) {
            lock(&self.sessions).remove(&pid);
            return Err(Trouble::Gone);
        }
        let session = {
            let mut all = lock(&self.sessions);
            if !all.contains_key(&pid) {
                all.retain(|pid, _| front::runs(*pid));
            }
            Arc::clone(all.entry(pid).or_insert_with(|| Arc::new(Mutex::new(Session::new(pid)))))
        };
        let mut session = lock(&session);
        let view = session.read(scope, until);
        if !matches!(view, Err(Trouble::Hung | Trouble::Gone)) {
            front::answered(app.run);
        }
        view
    }

    /// What the person is doing.
    pub fn person(&self) -> Person {
        Person { front: front::now(), idle: front::idle() }
    }
}
