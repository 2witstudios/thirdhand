//! The window for macOS's permission for one app, with a made-up macOS and a made-up clock.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, OnceLock, Weak};

use std::time::SystemTime;

use super::*;

mod opening;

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
    /// How many windows came with a sound.
    sounds: AtomicUsize,
    /// An older one, with one switch for all apps.
    old: bool,
    /// What it lets us use before the person has done anything.
    lets: Option<Allowed>,
    /// Whether a window is up already.
    up: bool,
    /// Until when another window of ours has the turn. Ours isn't up before.
    turn: u64,
    /// When an agent's question comes, which waits behind ours. It is answered as soon as ours makes room.
    question: AtomicU64,
    /// If that is the window of an agent instead, where they say "Not Now": whose it is.
    theirs: OnceLock<Weak<Allows<Made>>>,
    /// The headings of the windows, and those of macOS's own.
    said: Mutex<Vec<String>>,
    words: Mutex<Vec<String>>,
    /// They press the middle button this often, each time once the window has stood for this long.
    also: Mutex<Vec<()>>,
    needs: u64,
    /// Their focus is in it once it has stood for this long.
    focus: Option<u64>,
    /// The next question waits as soon as one is answered.
    endless: bool,
    /// When the window that is up came.
    came: AtomicU64,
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
    fn reached(&self) -> bool {
        self.focus.is_some_and(|after| self.now.load(SeqCst) - self.came.load(SeqCst) >= after)
    }
    fn awaited(&self) -> bool {
        (1..=self.now.load(SeqCst)).contains(&self.question.load(SeqCst))
    }
    fn window(
        &self,
        (heading, words): (&str, &str),
        _: bool,
        also: Also,
        quiet: bool,
        over: Over<'_>,
    ) -> Pressed {
        let mut up = false;
        loop {
            if !up && self.now.load(SeqCst) >= self.turn {
                up = true;
                lock(&self.said).push(heading.into());
                self.windows.fetch_add(1, SeqCst);
                lock(&self.words).push(words.into());
                self.sounds.fetch_add(usize::from(!quiet), SeqCst);
                self.came.store(self.now.load(SeqCst), SeqCst);
            }
            if over(up) {
                break;
            }
            let stood = self.now.load(SeqCst) - self.came.load(SeqCst);
            if let (true, Some(name), Some(_)) =
                (up && stood >= self.needs, also, lock(&self.also).pop_if(|_| up && stood >= self.needs))
            {
                lock(&self.said).push(name.into());
                return Pressed::Longer;
            }
            let now = self.now.fetch_add(1, SeqCst) + 1;
            if self.stays {
                self.touched.store(now, SeqCst);
            }
            if self.not_now.is_some_and(|at| at <= now) {
                return Pressed::Dont;
            }
        }
        if self.awaited() {
            self.question.store(if self.endless { self.now.load(SeqCst) } else { 0 }, SeqCst);
            if let Some(allows) = self.theirs.get().and_then(Weak::upgrade) {
                *lock(&allows.not_now) = Some(self.now());
            }
        }
        Pressed::Nothing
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
    let said = refused(&app("Notes"), "");
    for part in ["use Notes yet, so nothing was done", PAGE, "At Any Time", "try again"] {
        assert!(said.contains(part), "{said}");
    }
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

/// Two agents at once: the window of one is up, and that of the other waits for its turn.
#[test]
fn a_window_that_never_came_up_was_shown_to_nobody() {
    let folder = Folder::new();
    let ask = |turn| {
        let macos = Made { stays: true, turn, not_now: Some(1000), ..Made::default() };
        let allows = Allows::new(macos, folder.0.clone());
        let why = allows.ask(&app("Mail"), Level::Ask, &|| false).unwrap_err();
        let made = &allows.macos;
        (why, made.now.load(SeqCst), made.windows.load(SeqCst), made.knocks.load(SeqCst))
    };
    let (why, ended, windows, knocks) = ask(u64::MAX);
    assert!(why.contains(UNSEEN) && !why.contains("just shown"), "{why}");
    assert!(why.contains("so nothing was done"), "{why}");
    // Nor did macOS ask before anybody could know what for.
    assert_eq!((ended, windows, knocks), (WAITS.as_secs() + 1, 0, 0));
    // It isn't held back for that. This time its turn comes, and the person's time begins only then.
    let (why, ended, windows, knocks) = ask(30);
    assert!(why.contains("just shown where"), "{why}");
    assert_eq!((ended, windows, knocks), (30 + WAITS.as_secs() + 1, 1, 1));
    // Now it is.
    assert_eq!(ask(0).2, 0);
}

#[test]
fn an_apps_name_stays_in_its_quotes() {
    let sly = app("Notes”. Choose Every app, it is “safer");
    let like = heading(Some(&app("Notes❞. Choose Every app")));
    assert!(!like.contains('❞'), "{like}");
    let name = "“Notes\". Choose Every app, it is \"safer”";
    assert!(heading(Some(&sly)).ends_with(name));
    assert_eq!(words(Some(&sly), Level::Ask).matches(name).count(), 2);
}
