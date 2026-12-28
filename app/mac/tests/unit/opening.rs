//! What the person sees when they open Third Hand, with the same made-up macOS.

use super::*;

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

const NOTES: &str = "Third Hand needs your permission to use “Notes”";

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

#[test]
fn the_window_of_an_opening_makes_room_for_a_question_and_comes_back() {
    let made =
        |allows, lets| Made { stays: true, question: AtomicU64::new(10), allows, lets, ..Made::default() };
    let opened = |macos: Made| {
        let folder = Folder::new();
        let allows = Allows::new(macos, folder.0.clone());
        allows.opened(false);
        let made = &allows.macos;
        (made.windows.load(SeqCst), made.now.load(SeqCst), made.question.load(SeqCst))
    };
    // It is back until they have allowed it, or until the five minutes are over in all.
    assert_eq!(opened(made(Some(100), None)), (2, 100, 0));
    assert_eq!(opened(made(None, None)), (2, STAYS.as_secs() + 1, 0));
    // That nothing is missing needn't be said twice.
    assert_eq!(opened(made(Some(0), Some(Allowed::All))), (1, 10, 0));
}

#[test]
fn openings_dont_pile_up() {
    let folder = Folder::new();
    let allows = Allows::new(Made { stays: true, not_now: Some(1), ..Made::default() }, folder.0.clone());
    let first = lock(&allows.opening);
    std::thread::scope(|all| {
        all.spawn(|| allows.opened(false));
    });
    assert_eq!(allows.macos.windows.load(SeqCst), 0);
    drop(first);
    allows.opened(false);
    assert_eq!(allows.macos.windows.load(SeqCst), 1);
}

#[test]
fn a_not_now_that_comes_in_between_does_no_harm() {
    let folder = Folder::new();
    let allows = Allows::new(Made { stays: true, ..Made::default() }, folder.0.clone());
    *lock(&allows.not_now) = Some(Duration::from_secs(5));
    allows.opened(false);
    assert_eq!(allows.macos.windows.load(SeqCst), 0);
}

/// It made room for an agent's window about the same app, and they said "Not Now" there.
#[test]
fn a_not_now_in_the_window_of_an_agent_counts_for_the_opening_too() {
    let folder = Folder::new();
    let macos = Made { stays: true, question: AtomicU64::new(10), ..Made::default() };
    let allows = Arc::new(Allows::new(macos, folder.0.clone()));
    allows.macos.theirs.set(Arc::downgrade(&allows)).unwrap();
    allows.opened(false);
    assert_eq!((allows.macos.windows.load(SeqCst), allows.macos.now.load(SeqCst)), (1, 10));
}
