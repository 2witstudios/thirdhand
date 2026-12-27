//! The window for macOS's permission for one app, with a made-up macOS and a made-up clock.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};

use std::time::SystemTime;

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

/// One of its own for each test, gone afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("thirdhand-asked-{}-{}", std::process::id(), COUNT.fetch_add(1, SeqCst));
        Folder(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(name: &str) -> App {
    let kind = engine::hands::Kind::Ordinary;
    App { run: 1, name: name.into(), key: format!("com.{name}"), kind, running: true, installed: true }
}

/// Asks once, and says whether it was allowed, after how many seconds, and how often the window and the knock came.
fn asks(macos: Made) -> (bool, u64, usize, usize) {
    let folder = Folder::new();
    let allows = Allows::new(macos, folder.0.clone());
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
    let folder = Folder::new();
    // Each one is another copy of thirdhand, or the same after a restart.
    let windows = |name: &str, level: Level| {
        let allows = Allows::new(Made { stays: true, not_now: Some(0), ..Made::default() }, folder.0.clone());
        assert!(!allows.ask(&app(name), level, &|| false));
        allows.macos.windows.load(SeqCst)
    };
    assert_eq!((windows("Notes", Level::Ask), windows("Notes", Level::Ask)), (1, 0));
    assert_eq!(windows("Mail", Level::Ask), 1, "another app is another permission");
    // Where it asks for every app, that is one permission for all of them.
    assert_eq!(["Notes", "Mail", "Safari"].map(|name| windows(name, Level::Full)), [1, 0, 0]);
    let aged = |by: i64| {
        let now = SystemTime::now();
        let by_much = Duration::from_secs(by.unsigned_abs());
        let at = if by < 0 { now + by_much } else { now - by_much };
        File::open(folder.0.join("app com.Notes")).unwrap().set_modified(at).unwrap();
    };
    aged(PAUSE.as_secs() as i64 - 5);
    assert_eq!(windows("Notes", Level::Ask), 0);
    aged(PAUSE.as_secs() as i64 + 1);
    assert_eq!(windows("Notes", Level::Ask), 1);
    aged(-1000);
    assert_eq!(windows("Notes", Level::Ask), 1, "the clock was set back");
}

/// Only the window is held back. Whether it is allowed is looked at each time.
#[test]
fn a_permission_that_came_meanwhile_counts_at_once() {
    let folder = Folder::new();
    let made = |allows| Made { stays: true, not_now: Some(1), allows, ..Made::default() };
    let ask = |allows| {
        let allows = Allows::new(made(allows), folder.0.clone());
        (allows.ask(&app("Notes"), Level::Ask, &|| false), allows.macos.windows.load(SeqCst))
    };
    assert_eq!(ask(None), (false, 1));
    assert_eq!(ask(Some(0)), (true, 0));
}

#[test]
fn one_that_is_given_and_taken_away_again_is_a_new_question() {
    let folder = Folder::new();
    let given = Allows::new(Made { stays: true, allows: Some(3), ..Made::default() }, folder.0.clone());
    assert!(given.ask(&app("Notes"), Level::Ask, &|| false));
    assert!(first(&folder.0.join("app com.Notes")));
}

#[test]
fn an_apps_name_leads_nowhere_else() {
    let sly = App { key: "../../stopped/\0".into(), ..app("Notes") };
    assert_eq!(asked_for(&sly, Level::Ask), "app .._.._stopped__");
}

#[test]
fn an_agent_that_is_gone_keeps_no_window_open() {
    let folder = Folder::new();
    let allows = Allows::new(Made { stays: true, ..Made::default() }, folder.0.clone());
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
