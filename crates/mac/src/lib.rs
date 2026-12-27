//! The platform interface on the Mac: which apps there are, what they show, and who is in front, and doing
//! things to them.
#![cfg(target_os = "macos")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use engine::guard::Permit;
use engine::hands::{
    Action, Answer, App, Event, Hands, Menu, MenuItem, Moment, Person, Scope, Trouble, What,
};
use engine::view::View;

use objc2::rc::autoreleasepool;

mod act;
mod apps;
mod asking;
mod ax;
pub mod clock;
mod ears;
pub mod front;
pub mod helper;
mod hotkeys;
mod keys;
mod kinds;
mod menus;
pub mod person;
mod popups;
pub mod question;
pub mod quirks;
mod session;
mod start;
mod wake;
mod walk;
mod windows;

use act::No;
use ax::Lost;
use session::Session;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the person lets this program use Accessibility. Without it nothing here works. They can take it back at any
/// time, so whoever serves agents asks before each call. The answer can be old in a process that runs already: it was, a
/// moment after the permission was given and 1 s after it was taken, when a trial wrote that into macOS's own database
/// (run 52120092898). With the real switch it isn't measured.
pub fn is_allowed() -> bool {
    // SAFETY: takes nothing, and only gives an answer.
    unsafe { objc2_application_services::AXIsProcessTrusted() }
}

/// This computer's desktop. [`front::watch`] comes first.
#[derive(Default)]
pub struct Mac {
    sessions: Mutex<HashMap<i32, Arc<Mutex<Session>>>>,
}

impl Mac {
    /// What is known of a running app.
    fn session(&self, app: &App) -> Result<Arc<Mutex<Session>>, Trouble> {
        let pid = i32::try_from(app.run).ok().filter(|p| *p > 0).ok_or(Trouble::Gone)?;
        let mut all = lock(&self.sessions);
        if !front::runs(pid) {
            all.remove(&pid);
            return Err(Trouble::Gone);
        }
        if !all.contains_key(&pid) {
            all.retain(|pid, _| front::runs(*pid));
        }
        Ok(Arc::clone(all.entry(pid).or_insert_with(|| Arc::new(Mutex::new(Session::new(pid, &app.key))))))
    }

    /// Undoes what was asked of apps so that they would show their pages. Before the program ends.
    pub fn rest(&self) {
        lock(&self.sessions).clear();
    }

    fn carry_out(&self, permit: &Permit, until: Moment) -> Result<Answer, No> {
        let app = permit.app();
        if let Action::Start(file) = permit.action() {
            return start::start(app, file.as_deref(), permit.ticket(), until);
        }
        let session = self.session(app).map_err(|_| No::Gone)?;
        let mut session = lock(&session);
        act::act(&mut session, permit, until)
    }
}

/// Tells the front's record of an app that answered.
fn heard<T, E>(app: &App, answer: Result<T, E>, silent: impl Fn(&E) -> bool) -> Result<T, E> {
    if !answer.as_ref().is_err_and(silent) {
        front::answered(app.run);
    }
    answer
}

/// Every call lets go in the end of what macOS lent it. Otherwise that stays until the thread ends: 336 bytes for each
/// time it was asked whether an app still runs, and that is each read (run 52103990488).
fn pool<T>(does: impl FnOnce() -> T) -> T {
    autoreleasepool(|_| does())
}

impl Hands for Mac {
    fn now(&self) -> Moment {
        clock::now()
    }

    fn uptime(&self) -> Option<Duration> {
        clock::uptime()
    }

    fn apps(&self) -> Vec<App> {
        pool(apps::all)
    }

    fn find(&self, name: &str) -> Option<App> {
        pool(|| apps::find(name))
    }

    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        pool(|| {
            let session = self.session(app)?;
            let view = lock(&session).read(scope, until);
            heard(app, view, |e| matches!(e, Trouble::Hung | Trouble::Gone))
        })
    }

    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        pool(|| {
            let session = self.session(app)?;
            let items = menus::read(&mut lock(&session), which, until);
            heard(app, items, |e| matches!(e, Lost::Late | Lost::Gone)).map_err(session::trouble)
        })
    }

    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        pool(|| {
            // Said before the app is asked anything, since it can come forward by that at once.
            if !matches!(permit.action(), Action::Front | Action::Start(_)) {
                front::behind(permit.app().run, permit.ticket());
            }
            let done = self.carry_out(&permit, until);
            // Bringing it forward asks macOS and not the app.
            let asked = !matches!(permit.action(), Action::Front | Action::Start(_));
            if asked && !matches!(done, Ok(Answer::Silent) | Err(No::Hung | No::Gone)) {
                front::answered(permit.app().run);
            }
            done.map_err(|no| no.trouble(permit))
        })
    }

    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        pool(|| {
            let Ok(session) = self.session(app) else {
                if app.run > 0 {
                    return vec![Event { at: clock::now(), what: What::Quit }];
                }
                // It isn't running yet. Whatever rings may be it.
                ears::next(until);
                return Vec::new();
            };
            let key = {
                let mut session = lock(&session);
                session.listen(until);
                session.ears.key()
            };
            ears::take(key, until)
        })
    }

    fn person(&self) -> Person {
        pool(|| Person { front: front::now(), idle: front::still() })
    }

    fn give_back(&self) {
        pool(|| {
            front::give_back();
        })
    }
}
