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
    /// An older one, with one switch for all apps.
    old: bool,
    /// What it lets us use before the person has done anything.
    lets: Option<Allowed>,
    /// Whether a window is up already.
    up: bool,
    /// The headings of the windows, and those of macOS's own.
    said: Mutex<Vec<String>>,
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
    fn allowed(&self) -> Allowed {
        self.lets.unwrap_or(if self.may_use("") { Allowed::Chosen } else { Allowed::Nothing })
    }
    fn by_app(&self) -> bool {
        !self.old
    }
    fn asks(&self) {
        lock(&self.said).push("macOS asks".into());
    }
    fn forward(&self) -> bool {
        self.up
    }
    fn window(&self, heading: &str, _: &str, _: bool, over: &dyn Fn() -> bool) -> bool {
        lock(&self.said).push(heading.into());
        self.windows.fetch_add(1, SeqCst);
        while !over() {
            let now = self.now.fetch_add(1, SeqCst) + 1;
            if self.stays {
                self.touched.store(now, SeqCst);
            }
            if self.not_now.is_some_and(|at| at <= now) {
                return true;
            }
        }
        false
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
    // An agent is told that nothing was done, and whether the person was shown where.
    if let Err(why) = &done {
        assert!(why.contains("so nothing was done"));
        assert_eq!(
            why.contains("They were just shown where"),
            allows.macos.windows.load(SeqCst) == 1,
            "{why}"
        );
    }
    let done = done.is_ok();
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
        assert!(allows.ask(&app(name), level, &|| false).is_err());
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
    assert!(matches!(ask(None), (Err(_), 1)));
    // It took no time, so nothing has to be looked at again.
    assert_eq!(ask(Some(0)), (Ok(false), 0));
}

#[test]
fn one_that_is_given_and_taken_away_again_is_a_new_question() {
    let folder = Folder::new();
    let given = Allows::new(Made { stays: true, allows: Some(3), ..Made::default() }, folder.0.clone());
    assert_eq!(given.ask(&app("Notes"), Level::Ask, &|| false), Ok(true));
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
    assert!(allows.ask(&app("Notes"), Level::Ask, &|| true).is_err());
    assert_eq!(allows.macos.now.load(SeqCst), 0);
}

#[test]
fn the_way_that_fits_the_level_comes_first_and_the_other_is_there() {
    let at = |level: Level, what: &str| words(Some(&app("Notes")), level).find(what).unwrap();
    assert!(at(Level::Ask, "Choose Apps:") < at(Level::Ask, "Every app:"));
    assert!(at(Level::Full, "Every app:") < at(Level::Full, "Choose Apps:"));
}

#[test]
fn status_names_the_open_apps_by_whether_they_are_allowed() {
    let open = [(true, app("Notes")), (false, app("Mail")), (false, app("Safari"))];
    let said = status(Allowed::Chosen, &open, "");
    assert!(said.contains("open: Notes. Not allowed: Mail, Safari"), "{said}");
    assert!(status(Allowed::Chosen, &[], "").contains("open: none."));
    assert!(
        status(Allowed::Nothing, &open, "Accessibility, they turn on Third Hand").contains("Accessibility")
    );
}

#[test]
fn the_agent_hears_which_app_and_what_the_person_does() {
    let said = refused(&app("Notes"), false);
    for part in ["use Notes yet, so nothing was done", PAGE, "At Any Time", "try again"] {
        assert!(said.contains(part), "{said}");
    }
}

/// The headings of the windows that come if the app is opened, after an agent has asked for one if it did.
fn opens(macos: Made, asked: Option<Level>, stopped: bool) -> Vec<String> {
    let folder = Folder::new();
    let allows = Allows::new(macos, folder.0.clone());
    if let Some(level) = asked {
        let _ = allows.ask(&app("Notes"), level, &|| false);
    }
    allows.opened(stopped);
    std::mem::take(&mut *lock(&allows.macos.said))
}

const NOTES: &str = "Third Hand needs your permission to use Notes";

/// Whatever the pause says: an agent asked for it just now, and the person opens the app.
#[test]
fn opening_it_shows_what_is_missing_also_in_the_pause() {
    let made = || Made { stays: true, ..Made::default() };
    assert_eq!(opens(made(), Some(Level::Ask), false), [NOTES, NOTES]);
    let apps = "Third Hand needs your permission to use apps on this Mac";
    assert_eq!(opens(made(), None, false), [apps]);
    // They chose some, and this one isn't among them.
    let chosen = Made { lets: Some(Allowed::Chosen), ..made() };
    assert_eq!(opens(chosen, Some(Level::Ask), false), [NOTES, NOTES]);
}

#[test]
fn opening_it_says_so_if_nothing_is_missing() {
    let made = |lets| Made { stays: true, lets: Some(lets), allows: Some(0), ..Made::default() };
    for lets in [Allowed::All, Allowed::Chosen] {
        assert_eq!(opens(made(lets), Some(Level::Ask), false), ["Third Hand is ready"]);
        assert_eq!(opens(made(lets), None, true), ["Third Hand is stopped"]);
    }
    assert!(ready(Allowed::All, false).1.contains("every app."));
    assert!(ready(Allowed::Chosen, false).1.contains("the apps you chose."));
}

/// For an agent of which nothing is known, and whose person has set nothing.
#[test]
fn what_it_says_of_asking_is_so_at_ask_me_first() {
    use engine::rules::Answer;
    let answer = |id: &str| Level::Ask.rules().iter().find(|rule| rule.id == id).unwrap().answer;
    for what in ["ask/new_app", "ask/send", "ask/delete", "ask/pay"] {
        assert_eq!(answer(what), Answer::Ask, "{what}");
    }
}

#[test]
fn before_27_3_macos_has_a_window_of_its_own() {
    let old = |lets| Made { stays: true, old: true, lets: Some(lets), allows: Some(0), ..Made::default() };
    assert_eq!(opens(old(Allowed::Nothing), None, false), ["macOS asks"]);
    assert_eq!(opens(old(Allowed::All), None, false), ["Third Hand is ready"]);
}

#[test]
fn a_window_that_is_up_comes_forward_and_there_is_no_second() {
    assert!(opens(Made { up: true, ..Made::default() }, None, false).is_empty());
}

/// It closes by itself: once it is allowed, or after five minutes.
#[test]
fn the_window_of_an_opening_doesnt_stay_for_ever() {
    let after = |allows| {
        let folder = Folder::new();
        let allows = Allows::new(Made { stays: true, allows, ..Made::default() }, folder.0.clone());
        allows.opened(false);
        allows.macos.now.load(SeqCst)
    };
    assert_eq!((after(Some(100)), after(None)), (100, STAYS.as_secs() + 1));
}

/// A program can open the app again and again. A person has to touch the Mac for that.
#[test]
fn after_a_not_now_only_a_person_brings_it_back_at_once() {
    let folder = Folder::new();
    let macos = Made { stays: true, not_now: Some(5), ..Made::default() };
    let allows = Allows::new(macos, folder.0.clone());
    let opened = |at: u64, touched: u64| {
        allows.macos.now.store(at, SeqCst);
        allows.macos.touched.store(touched, SeqCst);
        allows.opened(false);
        allows.macos.windows.swap(0, SeqCst)
    };
    assert_eq!(opened(0, 0), 1);
    // They pressed "Not Now" at 5.
    assert_eq!(opened(20, 5), 0, "nobody has touched it since");
    assert_eq!(opened(30, 25), 1);
    // That ended at 31 with another "Not Now".
    assert_eq!(opened(31 + NOT_NOW.as_secs(), 31), 1, "a minute later it comes all the same");
}
