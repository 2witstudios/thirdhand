//! macOS's permission for one app, which it has from 27.3 on. An agent's first step in an app that isn't allowed brings up
//! a window of ours, since macOS shows none by itself: which app, and what the person does in System Settings. We press
//! nothing there for them. The person gets the same window when they open Third Hand.

use std::cell::Cell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

use engine::hands::App;
use engine::risk::quoted;
use engine::rules::Level;
use mac_hands::Allowed;
use mac_hands::question::Pressed;

use crate::screen::UNKNOWN;

/// How long a call waits for the person once they see the window, and only while they are there. As long for its turn.
const WAITS: Duration = Duration::from_secs(45);
/// How long ago they last touched the Mac if they are there.
const THERE: Duration = Duration::from_secs(60);
/// How long the window doesn't come back for the same permission. An agent may try again and again.
const PAUSE: Duration = Duration::from_secs(600);
/// How long it stays when the person opened Third Hand.
const STAYS: Duration = Duration::from_secs(300);
/// How long after a "Not Now" an opening shows nothing if nobody has touched the Mac since: then a program opened it.
const NOT_NOW: Duration = Duration::from_secs(60);

/// How long it stays at least each time that it comes after a question, however many more wait.
const HOLDS: Duration = Duration::from_secs(15);

const PAGE: &str = "System & App Protection Override";

pub(crate) type Also = Option<&'static str>;
/// Whether a window is over, by whether it is up.
pub(crate) type Over<'o> = &'o dyn Fn(bool) -> bool;

/// What this takes of macOS. In tests it is made up, since no hosted Mac has 27.3.
pub(crate) trait Macos: Sync {
    /// Some time that only goes on.
    fn now(&self) -> Duration;
    /// How long since the person last touched the Mac.
    fn idle(&self) -> Duration;
    fn may_use(&self, key: &str) -> bool;
    fn allowed(&self) -> Allowed;
    /// Whether the person can choose single apps. Before 27.3 they can't, and macOS has a window of its own.
    fn by_app(&self) -> bool;
    /// Shows that one.
    fn asks(&self);
    /// Has macOS ask the person by itself if they set the app to "Ask First".
    fn knock(&self, key: &str);
    /// Shows the window with a heading and words until `over` is true, or the person closes it: by its last button, or by that
    /// `also`, which is [`Pressed::Longer`]. `over` hears whether it is up: another one of ours may be. If it `leads` on, its
    /// first button opens System Settings, and leaves it open. A `quiet` one makes no sound.
    fn window(&self, says: (&str, &str), leads: bool, also: Also, quiet: bool, over: Over<'_>) -> Pressed;
    /// Whether another one waits behind the one that is up.
    fn awaited(&self) -> bool;
    /// Whether the person's focus is in the one that is up.
    fn reached(&self) -> bool;
    /// Brings the window of ours that is up to the front, whichever it is. False if none is.
    fn forward(&self) -> bool;
}

/// What the window of an opening needs of the agents, and does to them.
pub(crate) trait Agents {
    fn stopped(&self) -> bool;
    /// What the person has to know of the stop key, if it doesn't work.
    fn lost(&self) -> Option<&'static str>;
    /// Stops them, or lets them go on if they are `stopped`.
    fn turn(&self, stopped: bool);
}

pub(crate) struct Allows<M> {
    pub(crate) macos: M,
    /// A folder with a file for each permission that the window came up for, as old as that is. All copies share it, and it
    /// outlives them. Any program can change it: then the window comes once more, or an agent is only told.
    shown: PathBuf,
    /// The app that was asked for last, at which level.
    last: Mutex<Option<(App, Level)>>,
    /// When they last said "Not Now".
    not_now: Mutex<Option<Duration>>,
    /// Held while an opening is answered.
    opening: Mutex<()>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<M: Macos> Allows<M> {
    pub(crate) fn new(macos: M, shown: PathBuf) -> Allows<M> {
        Allows { macos, shown, last: Mutex::default(), not_now: Mutex::default(), opening: Mutex::default() }
    }

    /// They said "Not Now".
    fn not_now(&self) {
        *lock(&self.not_now) = Some(self.macos.now());
    }

    /// The person opened Third Hand: what is missing, or that nothing is, and the button that stops `agents` or lets them go on.
    /// It comes whenever they open it, also behind a question. It makes room for one at once, and comes back after it. From
    /// then on it stays for a while each time, or agents that ask without end would keep that button away. Its sound comes once.
    pub(crate) fn opened(&self, agents: &dyn Agents) {
        let (macos, began) = (&self.macos, self.macos.now());
        // Their last touch was the "Not Now" itself.
        let untouched = |at: Duration| {
            let ago = began.saturating_sub(at);
            ago < NOT_NOW && macos.idle() + Duration::from_secs(1) >= ago
        };
        let (mut waited, mut quiet) = (macos.forward(), false);
        let one = self.opening.try_lock();
        if matches!(one, Err(TryLockError::WouldBlock)) || lock(&self.not_now).is_some_and(untouched) {
            return;
        }
        let since = Cell::new(began);
        let late = || macos.now().saturating_sub(since.get()) > STAYS;
        loop {
            let (stopped, allowed) = (agents.stopped(), macos.allowed());
            if !stopped && allowed == Allowed::Nothing && !macos.by_app() {
                return macos.asks();
            }
            let last = lock(&self.last).clone().filter(|(app, _)| !macos.may_use(&app.key));
            let (app, level) = last.map_or((None, Level::Ask), |(app, level)| (Some(app), level));
            let missing = !stopped && (allowed == Allowed::Nothing || app.is_some());
            let any = || macos.allowed() != Allowed::Nothing;
            let given = || missing && app.as_ref().map_or_else(any, |app| macos.may_use(&app.key));
            let lost = agents.lost().filter(|_| !stopped);
            let (heading, words) = match (stopped, missing) {
                (true, _) => ("Third Hand is stopped".to_owned(), STOPPED.to_owned()),
                (_, true) => (heading(app.as_ref()), words(app.as_ref(), level)),
                _ if lost == Some(UNKNOWN) => ("The stop key may not work".to_owned(), ready(allowed)),
                _ if lost.is_some() => ("The stop key doesn't work".to_owned(), ready(allowed)),
                _ => ("Third Hand is ready".to_owned(), ready(allowed)),
            };
            // They have just opened it.
            let here = ("Open Third Hand to stop agents.", "Press Stop agents below.");
            let lost = lost.map_or(String::new(), |lost| lost.replace(here.0, here.1) + "\n\n");
            let button = if stopped { "Let agents go on" } else { "Stop agents" };
            let up_since = Cell::new(None);
            let over = |up: bool| {
                if up && up_since.get().is_none() {
                    up_since.set(Some(macos.now()));
                }
                let stood = up_since.get().map(|at| macos.now().saturating_sub(at));
                let room = macos.awaited() && !macos.reached() && (!waited || stood > Some(HOLDS));
                late() || (up && room) || given() || agents.stopped() != stopped
            };
            let pressed = macos.window((&heading, &(lost + &words)), missing, Some(button), quiet, &over);
            quiet |= up_since.get().is_some();
            match pressed {
                Pressed::Longer => agents.turn(stopped),
                Pressed::Dont if stopped || missing => return self.not_now(),
                Pressed::Dont => return,
                // They have seen this one, and it did its work.
                _ if given() && up_since.get().is_some() => return,
                // Without the stop key they need the button until they say otherwise.
                _ if late() && (stopped || agents.lost().is_none()) => return,
                _ if late() => since.set(macos.now()),
                _ => waited = true,
            }
        }
    }

    /// Whether macOS lets us use this app, or what the agent hears if not. If need be the person is asked for it: true once
    /// they have allowed it. Not if nobody is there, or if they were asked about it just now.
    pub(crate) fn ask(&self, app: &App, level: Level, gone: &dyn Fn() -> bool) -> Result<bool, String> {
        let (macos, began) = (&self.macos, self.macos.now());
        // Only the window is held back, never this look.
        if macos.may_use(&app.key) {
            return Ok(false);
        }
        *lock(&self.last) = Some((app.clone(), level));
        let shown = self.shown.join(asked_for(app, level));
        if macos.idle() > THERE || !first(&shown) {
            return Err(refused(app, ""));
        }
        let up_since = Cell::new(None);
        std::thread::scope(|all| {
            let pressed =
                macos.window((&heading(Some(app)), &words(Some(app), level)), true, None, false, &|up| {
                    if up && up_since.get().is_none() {
                        up_since.set(Some(macos.now()));
                        // Once, now that the window says what for. It can take a while.
                        all.spawn(|| macos.knock(&app.key));
                    }
                    let late = macos.now().saturating_sub(up_since.get().unwrap_or(began)) > WAITS;
                    late || gone() || macos.idle() > THERE || macos.may_use(&app.key)
                });
            if pressed == Pressed::Dont {
                self.not_now();
            }
        });
        let given = macos.may_use(&app.key);
        if given || up_since.get().is_none() {
            // Should they take it away again, that is a new question. And one that nobody saw doesn't count.
            let _ = std::fs::remove_file(&shown);
        }
        match up_since.get() {
            _ if given => Ok(true),
            Some(_) => Err(refused(app, " They were just shown where.")),
            None => Err(refused(app, UNSEEN)),
        }
    }
}

/// The permission that the window asks for, as the name of a file: every app, or this one.
fn asked_for(app: &App, level: Level) -> String {
    if level == Level::Full {
        return "every app".to_owned();
    }
    let plain = |c: char| if c.is_ascii_alphanumeric() || "-.".contains(c) { c } else { '_' };
    format!("app {}", app.key.chars().map(plain).take(200).collect::<String>())
}

/// Whether the window hasn't come up for this in a while, and notes that it does now. Not if that can't be noted.
fn first(shown: &Path) -> bool {
    let age = shown.metadata().and_then(|about| about.modified()).map(|at| at.elapsed());
    // One from the future, after the clock was set back, doesn't count.
    if matches!(age, Ok(Ok(age)) if age < PAUSE) {
        return false;
    }
    let _ = std::fs::remove_file(shown);
    let _ = shown.parent().map(std::fs::create_dir_all);
    File::create_new(shown).is_ok()
}

/// The app's own name, which can't end its quotes and go on as if we said it.
fn named(app: &App) -> String {
    quoted(&app.to_string())
}

fn heading(app: Option<&App>) -> String {
    format!("Third Hand needs your permission to use {}", app.map_or("apps on this Mac".to_owned(), named))
}

/// What the person does, both ways, with the one first that fits the level they chose. Without an app nobody asked for one.
fn words(app: Option<&App>, level: Level) -> String {
    let why = match app {
        Some(app) => format!("An agent wants to use {}, and macOS doesn't allow that yet.", named(app)),
        None => "macOS doesn't let agents use any app through it yet.".to_owned(),
    };
    let some = format!(
        "Choose Apps: add {}, set to At Any Time. With Ask First, macOS asks you again every day. More can be added there \
         whenever you like.",
        app.map_or("the apps that agents may use, each".to_owned(), named)
    );
    let every = "Every app: macOS then asks about none of them again, and lets Third Hand read all data on this Mac and \
                 everything you type.";
    let (first, second) = if level == Level::Full { (every, &*some) } else { (&*some, every) };
    format!(
        "{why} In System Settings, Privacy & Security, open {PAGE} and add Third Hand if it isn't there. Then choose one \
         of these:\n\n{first}\n\nOr {second}\n\nThis closes by itself once it is allowed."
    )
}

/// Any program can open Third Hand, too.
const STOPPED: &str =
    "You stopped it, so it does nothing for any agent. If you didn't open Third Hand just now, press OK.";

/// What stands there if nothing is missing.
fn ready(allowed: Allowed) -> String {
    let apps = if allowed == Allowed::Chosen { "the apps you chose" } else { "every app" };
    format!(
        "macOS lets Third Hand use {apps}. Agents ask you before they first use an app and before things like sending, \
         deleting or paying, unless you've set it differently."
    )
}

/// What the agent hears of a window that never came up.
const UNSEEN: &str =
    " They weren't shown where: another window of Third Hand was probably open. You can try again soon.";

/// What the agent hears of an app that isn't allowed, and of whether the person was shown it. Nothing was done then.
fn refused(app: &App, shown: &str) -> String {
    format!(
        "macOS doesn't let Third Hand use {app} yet, so nothing was done. Only the person can allow it: in System Settings, \
         Privacy & Security, {PAGE}, they add {app} for Third Hand and set it to At Any Time.{shown} Ask them to, and then \
         try again."
    )
}

/// What `thirdhand status` says of it. `open` are the apps that run, each with whether it is allowed. macOS gives no list
/// of those that were chosen.
pub(crate) fn status(allowed: Allowed, open: &[(bool, App)], to_do: &str) -> String {
    let names = |yes: bool| {
        let names: Vec<String> =
            open.iter().filter(|(may, _)| *may == yes).map(|(_, app)| app.to_string()).collect();
        if names.is_empty() { "none".to_owned() } else { names.join(", ") }
    };
    match allowed {
        Allowed::All => "macOS lets it use every app".to_owned(),
        Allowed::Nothing => {
            format!("macOS doesn't let it use any app yet: in System Settings, Privacy & Security, {to_do}")
        }
        Allowed::Chosen => format!(
            "macOS lets it use the apps you chose. Of those that are open: {}. Not allowed: {}",
            names(true),
            names(false)
        ),
    }
}

#[cfg(test)]
#[path = "../tests/unit/allows.rs"]
mod tests;
