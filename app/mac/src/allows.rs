//! macOS's permission for one app, which it has from 27.3 on. An agent's first step in an app that isn't allowed brings up
//! a window of ours, since macOS shows none by itself: which app, and what the person does in System Settings. We press
//! nothing there for them.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use engine::hands::App;
use engine::rules::Level;
use mac_hands::Allowed;

/// How long a call waits for the person, and only while they are there and the window is open.
const WAITS: Duration = Duration::from_secs(45);
/// How long ago they last touched the Mac if they are there.
const THERE: Duration = Duration::from_secs(60);
/// How long the window doesn't come back for the same app. An agent may try again and again.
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
    /// When the window last came up for an app.
    shown: Mutex<HashMap<String, Duration>>,
}

impl<M: Macos> Allows<M> {
    pub(crate) fn new(macos: M) -> Allows<M> {
        Allows { macos, shown: Mutex::default() }
    }

    /// Asks the person for the permission to use this app. True once it is there: then the call may be tried once more.
    /// False at once if nobody is there, or if they were asked about it just now.
    pub(crate) fn ask(&self, app: &App, level: Level, gone: &dyn Fn() -> bool) -> bool {
        let (macos, began) = (&self.macos, self.macos.now());
        if macos.idle() > THERE || !self.first(&app.key, began) {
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
        macos.may_use(&app.key)
    }

    fn first(&self, key: &str, now: Duration) -> bool {
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.retain(|_, at| now.saturating_sub(*at) < PAUSE);
        let first = !shown.contains_key(key);
        shown.entry(key.to_owned()).or_insert(now);
        first
    }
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
