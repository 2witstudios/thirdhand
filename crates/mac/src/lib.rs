//! The platform interface on the Mac: which apps there are, what they show, and who is in front, and doing
//! things to them.
#![cfg(target_os = "macos")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use engine::guard::Permit;
use engine::hands::{
    Action, Answer, App, Attaches, Clipboard, Event, Hands, Menu, MenuItem, Moment, Person, Scope, Trouble,
    What,
};
use engine::place::Place;
use engine::view::View;

use objc2::rc::autoreleasepool;

mod act;
mod allowed;
mod apps;
mod asking;
mod ax;
mod called;
mod click;
mod clipboard;
pub mod clock;
mod drawn;
mod ears;
mod files;
pub mod front;
pub mod helper;
mod hotkeys;
mod keys;
mod kinds;
mod locked;
mod menus;
mod opening;
mod panels;
pub mod person;
mod popups;
pub mod question;
pub mod quirks;
mod session;
mod sight;
mod start;
mod theirs;
mod touch;
mod typed;
mod wake;
mod walk;
mod windows;

use act::No;
pub use allowed::{Allowed, allowed, knock, may_use};
use ax::Lost;
use session::Session;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// This computer's desktop. [`front::watch`] comes first.
#[derive(Default)]
pub struct Mac {
    sessions: Mutex<HashMap<i32, Known>>,
}

/// What is known of the app with a process number, when that process began and the system's name for it.
type Known = (apps::Began, String, Arc<Mutex<Session>>);

impl Mac {
    /// What is known of a running app.
    fn session(&self, app: &App) -> Result<Arc<Mutex<Session>>, Trouble> {
        let pid = i32::try_from(app.run).ok().filter(|p| *p > 0).ok_or(Trouble::Gone)?;
        let mut all = lock(&self.sessions);
        // macOS uses a process number again. What was known of the one before is nothing to this one, and what is to be done
        // was meant for that.
        let started = apps::started(pid);
        let same = match all.get(&pid) {
            // One that is known by when it began stays so if AppKit can't name it now.
            Some((when, key, _)) => *when == started && *key == app.key && apps::is(pid, key) != Some(false),
            None => apps::is_surely(pid, &app.key),
        };
        if !same || !apps::runs(pid) {
            all.remove(&pid);
            return Err(Trouble::Gone);
        }
        if !all.contains_key(&pid) {
            all.retain(|pid, _| apps::runs(*pid));
        }
        let new = || (started, app.key.clone(), Arc::new(Mutex::new(Session::new(pid, &app.key))));
        Ok(Arc::clone(&all.entry(pid).or_insert_with(new).2))
    }

    /// The same, if macOS lets us use the app. Asked before each call into it: one that it refuses can bring up a question of
    /// macOS's own, and keys that are sent to such an app are dropped without an error.
    fn permitted(&self, app: &App) -> Result<Arc<Mutex<Session>>, Trouble> {
        if may_use(&app.key) { self.session(app) } else { Err(session::trouble(Lost::Refused)) }
    }

    /// Undoes what was asked of apps so that they would show their pages. Before the program ends.
    pub fn rest(&self) {
        lock(&self.sessions).clear();
    }

    fn carry_out(&self, permit: &Permit, until: Moment) -> Result<Answer, No> {
        // Where the pointer is now is what it is compared with.
        let _ = touch::still();
        let began = clock::now();
        sight::steps(None);
        let app = permit.app();
        if !may_use(&app.key) {
            return Err(No::NotAllowed);
        }
        // What `shut` says can be a moment old.
        if quirks::locked() {
            return Err(No::Cannot(session::SHUT));
        }
        // Before the app is asked anything, since it can come forward by that at once.
        if !matches!(permit.action(), Action::Front | Action::Start(_)) {
            front::behind(app.run, permit.ticket());
        }
        if let Action::Start(file) = permit.action() {
            return start::start(app, file.as_deref(), permit.ticket(), until);
        }
        let session = self.session(app).map_err(|_| No::Gone)?;
        if *permit.action() == Action::Front {
            // Nor is it waited for until another agent has read the app.
            let pid = i32::try_from(app.run).map_err(|_| No::Gone)?;
            let lent = act::lend(pid, permit, began, until)?;
            return Ok(if windows::out_of_the_dock(pid, until) { Answer::PutBack } else { lent });
        }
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

/// That the app has ended goes before any other reason: one that is just ending can say anything of its windows.
fn or_gone<T>(app: &App, done: Result<T, Trouble>, gone: Trouble) -> Result<T, Trouble> {
    let ended = || i32::try_from(app.run).is_ok_and(|pid| pid > 0 && apps::ended(pid));
    done.map_err(|why| if ended() { gone } else { why })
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

    fn shut(&self) -> Option<&'static str> {
        locked::lately().then_some(session::SHUT)
    }

    fn apps(&self) -> Vec<App> {
        pool(apps::all)
    }

    fn find(&self, name: &str) -> Option<App> {
        pool(|| apps::find(name))
    }

    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        pool(|| {
            let until = quirks::sooner(until);
            let session = self.permitted(app)?;
            let view = lock(&session).read(scope, until);
            heard(app, or_gone(app, view, Trouble::Gone), |e| {
                matches!(e, Trouble::Hung | Trouble::Gone | Trouble::Cannot(allowed::NOT_ALLOWED))
            })
        })
    }

    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        pool(|| {
            let until = quirks::sooner(until);
            let session = self.permitted(app)?;
            let items = menus::read(&mut lock(&session), which, until);
            let items = heard(app, items, |e| matches!(e, Lost::Late | Lost::Gone | Lost::Refused));
            or_gone(app, items.map_err(session::trouble), Trouble::Gone)
        })
    }

    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        pool(|| {
            let done = self.carry_out(&permit, until);
            // Bringing it forward asks macOS and not the app.
            let asked = !matches!(permit.action(), Action::Front | Action::Start(_));
            if asked && !matches!(done, Ok(Answer::Silent) | Err(No::Hung | No::Gone | No::NotAllowed)) {
                front::answered(permit.app().run);
            }
            let app = permit.app().clone();
            // `Gone` is also said of a control, so this says that it is the app.
            let gone = Trouble::Cannot("The app is no longer running.");
            or_gone(&app, done.map_err(|no| no.trouble(permit)), gone)
        })
    }

    fn clipboard(&self) -> Option<Clipboard> {
        Some(pool(clipboard::now))
    }

    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        pool(|| {
            let Ok(session) = self.session(app) else {
                if app.run > 0 {
                    let mut last = i32::try_from(app.run).map(typed::take).unwrap_or_default();
                    last.push(Event { at: clock::now(), what: What::Quit });
                    return last;
                }
                // It isn't running yet. Whatever rings may be it.
                ears::next(until);
                return Vec::new();
            };
            let key = {
                let mut session = lock(&session);
                // That it ended is known without asking it.
                if may_use(&app.key) {
                    session.listen(until);
                }
                session.ears.key()
            };
            ears::take(key, until)
        })
    }

    fn attaches(&self, path: &str) -> Option<Attaches> {
        files::attaches(path)
    }

    fn awaits(&self, app: &App, page: &Place) {
        if let Ok(session) = self.session(app) {
            lock(&session).files.asked.awaits(page);
        }
    }

    fn person(&self) -> Person {
        pool(|| {
            front::back::somebody();
            Person { front: front::now(), idle: touch::still() }
        })
    }

    fn give_back(&self) {
        pool(|| {
            front::give_back();
        })
    }
}
