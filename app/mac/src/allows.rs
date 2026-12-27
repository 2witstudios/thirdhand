//! macOS's permission for one app, which it has from 27.3 on. An agent's first step in an app that isn't allowed brings up
//! a window of ours, since macOS shows none by itself: which app, and what the person does in System Settings. We press
//! nothing there for them.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use engine::hands::App;
use engine::rules::Level;
use mac_hands::Allowed;

/// How long a call waits for the person, and only while they are there and the window is open.
const WAITS: Duration = Duration::from_secs(45);
/// How long ago they last touched the Mac if they are there.
const THERE: Duration = Duration::from_secs(60);
/// How long the window doesn't come back for the same permission. An agent may try again and again.
const PAUSE: Duration = Duration::from_secs(600);

const PAGE: &str = "System & App Protection Override";

/// What this takes of macOS. In tests it is made up, since no hosted Mac has 27.3.
pub(crate) trait Macos: Sync {
    /// Some time that only goes on.
    fn now(&self) -> Duration;
    /// How long since the person last touched the Mac.
    fn idle(&self) -> Duration;
    fn may_use(&self, key: &str) -> bool;
    /// Has macOS ask the person by itself if they set the app to "Ask First".
    fn knock(&self, key: &str);
    /// Shows the window until the person says "Not Now" or `over` is true. Its other button leads to System Settings, and
    /// leaves it open.
    fn window(&self, heading: &str, words: &str, over: &dyn Fn() -> bool);
}

pub(crate) struct Allows<M> {
    macos: M,
    /// A folder with a file for each permission that the window came up for, as old as that is. All copies share it, and it
    /// outlives them. Any program can change it: then the window comes once more, or an agent is only told.
    shown: PathBuf,
}

impl<M: Macos> Allows<M> {
    pub(crate) fn new(macos: M, shown: PathBuf) -> Allows<M> {
        Allows { macos, shown }
    }

    /// Asks the person for the permission to use this app. True once it is there: then the call may be tried once more.
    /// False at once if nobody is there, or if they were asked about it just now.
    pub(crate) fn ask(&self, app: &App, level: Level, gone: &dyn Fn() -> bool) -> bool {
        let (macos, began) = (&self.macos, self.macos.now());
        // It may have come since the call was refused. Only the window is held back, never this look.
        if macos.may_use(&app.key) {
            return true;
        }
        let shown = self.shown.join(asked_for(app, level));
        if macos.idle() > THERE || !first(&shown) {
            return false;
        }
        std::thread::scope(|all| {
            // Once, now that the window says what for. It can take a while.
            all.spawn(|| macos.knock(&app.key));
            macos.window(&heading(app), &words(app, level), &|| {
                let late = macos.now().saturating_sub(began) > WAITS;
                late || gone() || macos.idle() > THERE || macos.may_use(&app.key)
            });
        });
        let there = macos.may_use(&app.key);
        if there {
            // Should they take it away again, that is a new question.
            let _ = std::fs::remove_file(&shown);
        }
        there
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

fn heading(app: &App) -> String {
    format!("Third Hand needs your permission to use {app}")
}

/// What the person does, both ways, with the one first that fits the level they chose.
fn words(app: &App, level: Level) -> String {
    let some = format!(
        "Choose Apps: add {app} and set it to At Any Time. With Ask First, macOS asks you again every day. Add other apps \
         that agents may use in the same place, if you already know them."
    );
    let every = "Every app: macOS then asks about none of them again, and lets Third Hand read all data on this Mac and \
                 everything you type.";
    let (first, second) = if level == Level::Full { (every, &*some) } else { (&*some, every) };
    format!(
        "An agent wants to use {app}, and macOS doesn't allow that yet. In System Settings, Privacy & Security, open \
         {PAGE} and add Third Hand if it isn't there. Then choose one of these:\n\n{first}\n\nOr {second}\n\nThis closes \
         by itself once it is allowed."
    )
}

/// What the agent hears of an app that isn't allowed. Nothing was done then.
pub(crate) fn refused(app: &App) -> String {
    format!(
        "macOS doesn't let Third Hand use {app} yet, so nothing was done. Only the person can allow it: in System Settings, \
         Privacy & Security, {PAGE}, they add {app} for Third Hand and set it to At Any Time. Ask them to, and then try \
         again."
    )
}

/// What `thirdhand status` says of it. `open` are the apps that run, each with whether it is allowed. macOS gives no list
/// of those that were chosen.
pub(crate) fn status(allowed: Allowed, open: &[(App, bool)], to_do: &str) -> String {
    let names = |yes: bool| {
        let names: Vec<String> =
            open.iter().filter(|(_, may)| *may == yes).map(|(app, _)| app.to_string()).collect();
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
