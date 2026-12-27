//! The window for macOS's permission for one app, with a made-up macOS and a made-up clock.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};

use super::*;

/// A made-up macOS 27.3, where a second passes each time the window looks whether it is over.
#[derive(Default)]
struct Made {
    now: AtomicU64,
    /// When the person last touched it.
    touched: AtomicU64,
    /// Whether they stay at the Mac.
    stays: bool,
    /// When they allow the app, if they do.
    allows: Option<u64>,
    /// When they press "Not Now".
    not_now: Option<u64>,
    windows: AtomicUsize,
    knocks: AtomicUsize,
}

impl Macos for Made {
    fn now(&self) -> Duration {
        Duration::from_secs(self.now.load(SeqCst))
    }
    fn idle(&self) -> Duration {
        Duration::from_secs(self.now.load(SeqCst) - self.touched.load(SeqCst))
    }
    fn may_use(&self, _: &str) -> bool {
        self.allows.is_some_and(|at| at <= self.now.load(SeqCst))
    }
    fn knock(&self, _: &str) {
        self.knocks.fetch_add(1, SeqCst);
    }
    fn window(&self, _: &str, _: &str, over: &dyn Fn() -> bool) {
        self.windows.fetch_add(1, SeqCst);
        while !over() {
            let now = self.now.fetch_add(1, SeqCst) + 1;
            if self.stays {
                self.touched.store(now, SeqCst);
            }
            if self.not_now.is_some_and(|at| at <= now) {
                return;
            }
        }
    }
}

fn app(name: &str) -> App {
    let kind = engine::hands::Kind::Ordinary;
    App { run: 1, name: name.into(), key: format!("com.{name}"), kind, running: true, installed: true }
}

/// Asks once, and says whether it was allowed, after how many seconds, and how often the window and the knock came.
fn asks(macos: Made) -> (bool, u64, usize, usize) {
    let allows = Allows::new(macos);
    let done = allows.ask(&app("Notes"), Level::Ask, &|| false);
    let made = &allows.macos;
    (done, made.now.load(SeqCst), made.windows.load(SeqCst), made.knocks.load(SeqCst))
}

#[test]
fn it_goes_on_as_soon_as_the_person_has_allowed_it() {
    assert_eq!(asks(Made { stays: true, allows: Some(12), ..Made::default() }), (true, 12, 1, 1));
}

#[test]
fn it_waits_no_longer_than_that_and_not_after_a_no() {
    assert_eq!(asks(Made { stays: true, allows: Some(200), ..Made::default() }), (false, 46, 1, 1));
    assert_eq!(asks(Made { stays: true, not_now: Some(5), ..Made::default() }), (false, 5, 1, 1));
}

#[test]
fn nobody_is_waited_for_who_isnt_there() {
    let away = || Made { now: AtomicU64::new(100), ..Made::default() };
    assert_eq!(asks(away()), (false, 100, 0, 0));
    // Somebody who leaves meanwhile: touched at 60, gone since.
    let leaves = Made { now: AtomicU64::new(100), touched: AtomicU64::new(60), ..Made::default() };
    assert_eq!(asks(leaves), (false, 121, 1, 1));
}

#[test]
fn an_agent_that_tries_again_brings_no_second_window() {
    let allows = Allows::new(Made { stays: true, not_now: Some(0), ..Made::default() });
    let ask = |name: &str| allows.ask(&app(name), Level::Ask, &|| false);
    assert!(!ask("Notes") && !ask("Notes"));
    assert_eq!(allows.macos.windows.load(SeqCst), 1);
    assert!(!ask("Mail"));
    assert_eq!(allows.macos.windows.load(SeqCst), 2, "another app is another question");
    for at in [&allows.macos.now, &allows.macos.touched] {
        at.fetch_add(PAUSE.as_secs() + 1, SeqCst);
    }
    assert!(!ask("Notes"));
    assert_eq!(allows.macos.windows.load(SeqCst), 3);
}

#[test]
fn an_agent_that_is_gone_keeps_no_window_open() {
    let allows = Allows::new(Made { stays: true, ..Made::default() });
    assert!(!allows.ask(&app("Notes"), Level::Ask, &|| true));
    assert_eq!(allows.macos.now.load(SeqCst), 0);
}

#[test]
fn the_way_that_fits_the_level_comes_first_and_the_other_is_there() {
    let at = |level: Level, what: &str| words(&app("Notes"), level).find(what).unwrap();
    assert!(at(Level::Ask, "Choose Apps:") < at(Level::Ask, "Every app:"));
    assert!(at(Level::Full, "Every app:") < at(Level::Full, "Choose Apps:"));
}

#[test]
fn status_names_the_open_apps_by_whether_they_are_allowed() {
    let open = [(app("Notes"), true), (app("Mail"), false), (app("Safari"), false)];
    let said = status(Allowed::Chosen, &open, "");
    assert!(said.contains("open: Notes. Not allowed: Mail, Safari"), "{said}");
    assert!(status(Allowed::Chosen, &[], "").contains("open: none."));
    assert!(
        status(Allowed::Nothing, &open, "Accessibility, they turn on Third Hand").contains("Accessibility")
    );
}

#[test]
fn the_agent_hears_which_app_and_what_the_person_does() {
    let said = refused(&app("Notes"));
    for part in ["use Notes yet, so nothing was done", PAGE, "At Any Time", "try again"] {
        assert!(said.contains(part), "{said}");
    }
}
