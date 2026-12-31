//! The platform interface on Windows: reading through UI Automation, and acting the way each toolkit's
//! own apps hear of it.
#![cfg(windows)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use engine::guard::Permit;
use engine::hands::{
    Action, Answer, App, Attaches, Event, Hands, Menu, MenuItem, Moment, Person, Scope, Trouble,
};
use engine::place::Place;
use engine::view::View;

mod act;
mod apps;
mod bar;
mod bars;
mod beside;
mod boxes;
mod choice;
mod claim;
mod classic;
mod clicks;
mod clock;
mod cursor;
mod desk;
mod devices;
mod drawn;
mod ears;
mod files;
mod focus;
mod frames;
mod front;
mod held;
pub mod icon;
pub mod kept;
mod keys;
mod kinds;
mod landed;
mod look;
mod menus;
mod order;
mod pages;
mod panels;
pub mod person;
pub mod pipe;
mod popups;
mod preview;
mod process;
pub mod programs;
pub mod question;
mod quirks;
mod read;
mod rows;
mod session;
mod sight;
pub mod signed;
mod start_menu;
mod taken;
mod ticks;
mod turn;
mod typed;
mod uia;
mod used;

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
    const CHOOSING: No = No::Cannot("the person is just choosing a window");
    const UNTOLD: No = No::Cannot("it can't be told what the cursor is in; click the control first");
    const THEIRS: No = No::Cannot(
        "the person is in another window of this app, and its windows share one keyboard: this would take what they type, or type into their window. Nothing was done. Do it another way, or once they have left the app",
    );
    const UNLEFT: No = No::Cannot(
        "Nothing was pressed. Text you typed in this window is in its field, but the app may take it only once the field is left, and that can't be done just now, for instance while the person is in another window of this app. Press again later.",
    );
    const CAME: No = No::Cannot(
        "the person came to another window of this app just as this one took the keyboard, so it ended there: what they typed in that moment may be in this window. Check it, and tell them",
    );

    fn trouble(self, permit: Permit) -> Trouble {
        let why = if self == No::Front { person::can_work(true).err() } else { Some(self) };
        why.map_or(Trouble::NeedsFront(permit), No::reading)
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

/// What sort of action it is, and on what sort of control. What it holds is the app's or the person's.
fn kind(action: &Action) -> String {
    let name: String = format!("{action:?}").chars().take_while(char::is_ascii_alphabetic).collect();
    action.control().map_or_else(|| name.clone(), |c| format!("{name} {:?}", c.role))
}

/// This computer's desktop.
#[derive(Default)]
pub struct Windows {
    sessions: Mutex<HashMap<u32, Arc<Mutex<Session>>>>,
    /// The files opened through here, each with its app. Not every app shows them on its command line.
    opened: Mutex<Vec<(String, PathBuf)>>,
}

impl Windows {
    /// Begins to listen to the desktop.
    pub fn new() -> Windows {
        uia::start();
        ears::start();
        drawn::start();
        Windows::default()
    }

    fn session(&self, run: u64) -> Result<Arc<Mutex<Session>>, No> {
        let pid = u32::try_from(run).map_err(|_| No::Gone)?;
        let mut all = lock(&self.sessions);
        if !ears::listen(pid) {
            all.remove(&pid);
            return Err(No::Gone);
        }
        Ok(Arc::clone(all.entry(pid).or_insert_with(|| Arc::new(Mutex::new(Session::new(pid))))))
    }

    fn carry_out(&self, permit: &Permit, until: Moment) -> Result<Answer, No> {
        person::can_work(false)?;
        if let Action::Start(file) = permit.action() {
            let app = permit.app();
            let before = desk::open();
            let pid = apps::start(app, file.as_deref(), permit.ticket())?;
            // One that runs already can show a new window for it, whichever process was started.
            for run in [Some(pid.into()), app.running.then_some(app.run)].into_iter().flatten() {
                if let Ok(session) = self.session(run) {
                    let facts = &mut lock(&session).facts;
                    facts.whose = permit.agent();
                    facts.opens(before.clone());
                }
            }
            if let Some(file) = file {
                lock(&self.opened).push((app.key.clone(), PathBuf::from(file)));
            }
            return Ok(Answer::Shown);
        }
        let session = self.session(permit.app().run)?;
        let mut session = lock(&session);
        session.facts.whose = permit.agent();
        session.spares = permit.beside_cursor();
        let answer = act::act(&mut session, permit, until);
        if answer.is_ok_and(|a| a != Answer::Silent) {
            front::answered(permit.app().run);
        }
        answer
    }
}

impl Hands for Windows {
    fn now(&self) -> Moment {
        clock::now()
    }

    fn uptime(&self) -> Option<std::time::Duration> {
        // Counts sleep too: https://learn.microsoft.com/windows/win32/sysinfo/windows-time
        Some(std::time::Duration::from_millis(ears::tick()))
    }

    fn apps(&self) -> Vec<App> {
        apps::running()
    }

    fn find(&self, name: &str) -> Option<App> {
        apps::find(name)
    }

    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        let session = self.session(app.run).map_err(No::reading)?;
        let mut session = lock(&session);
        // A Store app's name is written one way in the Start menu and another by the running app.
        let same = |o: &&(String, PathBuf)| o.0.eq_ignore_ascii_case(&app.key);
        session.knows(lock(&self.opened).iter().filter(same).map(|o| &o.1));
        let view = session.read(scope, until).map_err(No::reading)?;
        front::answered(app.run);
        Ok(view)
    }

    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        let session = self.session(app.run).map_err(No::reading)?;
        let mut session = lock(&session);
        let windows = session.in_order();
        let list = if menus::has_bar(&windows) {
            menus::list(&windows, which, until)
        } else {
            let mut judged = None;
            if matches!(which, Menu::Under(_)) {
                // It is opened to be read.
                person::can_work(false).map_err(No::reading)?;
            }
            if let Menu::Under(path @ [_, ..]) = which
                && session.in_front()
            {
                // It is opened to be read, and what the person types would go into it.
                let window = bars::window_of(&session, path, until).map_err(No::reading)?;
                session.sure_of(window, false).map_err(No::reading)?;
                judged = Some(window);
            }
            if !session.in_front() && matches!(which, Menu::Under(_)) {
                // It is opened to be read, and some bring their window forward with it.
                front::watch(session.pid, front::READING);
            }
            bars::list(session.pid, &|| session.in_order(), judged, which, until)
        };
        list.map_err(No::reading)
    }

    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        let began = clock::now();
        let answer = self.carry_out(&permit, until);
        clock::trace(&format!("{}: {answer:?} after {:?}", kind(permit.action()), clock::now().since(began)));
        answer.map_err(|no| no.trouble(permit))
    }

    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        let pid = u32::try_from(app.run).unwrap_or_default();
        ears::listen(pid);
        ears::events(pid, until)
    }

    fn awaits(&self, app: &App, page: &Place) {
        if let Ok(session) = self.session(app.run) {
            lock(&session).asked.awaits(page);
        }
    }

    fn attaches(&self, path: &str) -> Attaches {
        files::attaches(path)
    }

    fn person(&self) -> Person {
        Person { front: front::known(), idle: ears::idle() }
    }

    fn give_back(&self) {
        front::give_back();
    }
}

#[cfg(test)]
mod tests {
    use engine::view::{Control, Role};

    use super::*;

    #[test]
    fn a_trace_says_nothing_of_what_a_control_or_a_step_holds() {
        let field = || Control {
            label: "Private".into(),
            value: "secret".into(),
            role: Role::Field,
            ..Control::default()
        };
        let item = MenuItem { path: vec!["Private".into()], leads: false };
        assert_eq!(kind(&Action::Write(field(), "secret".into())), "Write Field");
        assert_eq!(kind(&Action::Pick { of: field(), option: field() }), "Pick Field");
        assert_eq!(kind(&Action::Menu(item)), "Menu");
        let chord = engine::chord::Chord::parse("ctrl+q").unwrap_or_default();
        assert_eq!(kind(&Action::Keys(chord, Some(field()))), "Keys Field");
        assert_eq!(kind(&Action::Start(Some("private.txt".into()))), "Start");
    }
}
