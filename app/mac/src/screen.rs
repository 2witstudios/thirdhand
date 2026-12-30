//! What the process that stays shows the person: questions, and what macOS doesn't let it do yet.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, Instant};

use engine::guard::{Question, Said};
use engine::hands::{App, Hands};
use engine::rules::Level;
use mac_app::{exchange, permission};
use mac_hands::person::{StopKey, stop_key_now};
use mac_hands::question::{self, Pressed, confirm, tell};
use mac_hands::{Allowed, Mac, allowed, knock, may_use};
use server::Window;

use crate::allows::{Allows, Also, Macos, Over, status};

/// The window. With `refuse_all` nobody is asked, and the answer is no.
pub(crate) struct Screen {
    pub(crate) refuse_all: bool,
    pub(crate) allows: Arc<Allows<Real>>,
    /// When it was last looked whether the stop key works, and what came of it.
    pub(crate) key: Mutex<(Option<Instant>, StopKey)>,
}

/// How often that is looked at, at most: a press can be lost just then. One that isn't known to work is tried each time.
const KEY: Duration = Duration::from_secs(10);
/// The process ends, so nobody hears the answer to a question any more.
pub(crate) static ENDS: AtomicBool = AtomicBool::new(false);
const UNSEEN: &str = "The person was never shown this question. You can ask again";
pub(crate) const TAKEN: &str =
    "Control-Option-Escape doesn't work now, because another app has it. Open Third Hand to stop agents.";
pub(crate) const UNKNOWN: &str = "Control-Option-Escape may not work now. Open Third Hand to stop agents.";

/// macOS as it is. With `refuse_all` nothing is shown, as if they closed it at once.
pub(crate) struct Real {
    pub(crate) hands: Arc<Mac>,
    pub(crate) refuse_all: bool,
}

/// Opens System Settings where the permission is given. What is done there is the person's.
fn settings() {
    let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
    let _ = Command::new("/usr/bin/open").arg(page).status();
}

impl Macos for Real {
    fn now(&self) -> Duration {
        self.hands.now().0
    }
    fn idle(&self) -> Duration {
        self.hands.person().idle
    }
    fn may_use(&self, key: &str) -> bool {
        may_use(key)
    }
    fn allowed(&self) -> Allowed {
        allowed()
    }
    fn by_app(&self) -> bool {
        permission::by_app()
    }
    fn knock(&self, key: &str) {
        knock(key);
    }
    fn asks(&self) {
        permission::ask();
    }
    fn window(&self, says: (&str, &str), leads: bool, also: Also, quiet: bool, over: Over<'_>) -> Pressed {
        let lead = leads.then_some(("Open System Settings", settings as fn()));
        let close = if leads { "Not Now" } else { "OK" };
        if self.refuse_all {
            return Pressed::Dont;
        }
        tell(says.0, says.1, lead, also, close, quiet, &|| over(question::is_up()))
    }
    fn awaited(&self) -> bool {
        question::awaited()
    }
    fn reached(&self) -> bool {
        question::reached()
    }
    fn forward(&self) -> bool {
        question::forward()
    }
}

impl Window for Screen {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        if self.refuse_all {
            return Said::No;
        }
        let longer = server::longer(question).map(|(button, _)| button);
        match confirm(&server::heading(question), &server::words(question, true), longer, over) {
            Pressed::Once => Said::Once,
            Pressed::Longer => Said::Job,
            Pressed::Dont => Said::No,
            Pressed::Nothing => Said::Nothing,
            Pressed::Unseen => Said::Unanswered(UNSEEN),
        }
    }

    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
        !self.refuse_all && confirm(heading, words, None, &|| over() || ENDS.load(Relaxed)) == Pressed::Once
    }

    fn reached(&self) -> bool {
        question::reached()
    }

    fn stop_key(&self, at_work: bool) -> Option<&'static str> {
        let mut last = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if !at_work && (last.1 == StopKey::Unknown || last.0.is_none_or(|at| at.elapsed() > KEY)) {
            *last = (Some(Instant::now()), stop_key_now());
        }
        match last.1 {
            StopKey::Works => None,
            StopKey::Taken => Some(TAKEN),
            StopKey::Unknown => Some(UNKNOWN),
        }
    }

    fn before(&self) -> Option<String> {
        exchange::before().ok().map(|before| before.version)
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        static ASKED: Once = Once::new();
        if may_use(&app.key) {
            return Ok(false);
        }
        if !permission::by_app() {
            // Only once, since an agent may try again and again.
            ASKED.call_once(permission::ask);
            return Err(format!(
                "Third Hand doesn't have macOS's permission to use other apps, so nothing was done. Only the person can \
                 give it: in System Settings, Privacy & Security, {}. Ask them to, and then try again.",
                permission::to_do()
            ));
        }
        self.allows.ask(app, level, over)
    }

    fn allowed(&self) -> Option<String> {
        let open = self.allows.macos.hands.apps().into_iter().map(|app| (may_use(&app.key), app));
        Some(status(allowed(), &open.collect::<Vec<_>>(), permission::to_do()))
    }
}
