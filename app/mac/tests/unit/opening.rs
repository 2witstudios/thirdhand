//! What the person sees when they open Third Hand, with the same made-up macOS.

use super::*;
use crate::screen::TAKEN;

/// The headings of the windows that come if the app is opened, after an agent has asked for one if it did.
fn opens(macos: Made, asked: Option<Level>, stopped: bool) -> Vec<String> {
    let folder = Folder::new();
    let allows = Allows::new(macos, folder.0.clone());
    if let Some(level) = asked {
        let _ = allows.ask(&app("Notes"), level, &|| false);
    }
    allows.opened(&Theirs { stopped: Mutex::new(stopped), ..Theirs::default() });
    std::mem::take(&mut *lock(&allows.macos.said))
}

/// The agents, and what the person did to them.
#[derive(Default)]
struct Theirs<'a> {
    stopped: Mutex<bool>,
    lost: Option<&'static str>,
    /// They press the stop key then.
    key: Option<(u64, &'a Made)>,
}

impl Agents for Theirs<'_> {
    fn stopped(&self) -> bool {
        *lock(&self.stopped) || self.key.is_some_and(|(at, macos)| at <= macos.now.load(SeqCst))
    }
    fn lost(&self) -> Option<&'static str> {
        self.lost
    }
    fn turn(&self, stopped: bool) {
        *lock(&self.stopped) = !stopped;
    }
}

fn opened(allows: &Allows<Made>) {
    allows.opened(&Theirs::default());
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
    assert!(ready(Allowed::All).contains("every app."));
    assert!(ready(Allowed::Chosen).contains("the apps you chose."));
}

#[test]
fn before_27_3_macos_has_a_window_of_its_own() {
    let old = |lets| Made { stays: true, old: true, lets: Some(lets), allows: Some(0), ..Made::default() };
    assert_eq!(opens(old(Allowed::Nothing), None, false), ["macOS asks"]);
    assert_eq!(opens(old(Allowed::All), None, false), ["Third Hand is ready"]);
}

/// A question of an agent, for one.
#[test]
fn it_comes_after_a_window_that_is_up() {
    let ready = |up| Made { stays: true, up, turn: 40, lets: Some(Allowed::All), ..Made::default() };
    assert_eq!(opens(ready(true), None, false), ["Third Hand is ready"]);
    // Its own needn't come twice, and is brought forward.
    let folder = Folder::new();
    let allows = Allows::new(ready(true), folder.0.clone());
    let _one = lock(&allows.opening);
    std::thread::scope(|all| drop(all.spawn(|| opened(&allows))));
    assert!(lock(&allows.macos.said).is_empty());
}

/// It closes by itself: once it is allowed, or after five minutes.
#[test]
fn the_window_of_an_opening_doesnt_stay_for_ever() {
    let after = |allows| {
        let folder = Folder::new();
        let allows = Allows::new(Made { stays: true, allows, ..Made::default() }, folder.0.clone());
        opened(&allows);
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
    let after = |at: u64, touched: u64| {
        allows.macos.now.store(at, SeqCst);
        allows.macos.touched.store(touched, SeqCst);
        opened(&allows);
        allows.macos.windows.swap(0, SeqCst)
    };
    assert_eq!(after(0, 0), 1);
    // They pressed "Not Now" at 5.
    assert_eq!(after(20, 5), 0, "nobody has touched it since");
    assert_eq!(after(30, 25), 1);
    // That ended at 31 with another "Not Now".
    assert_eq!(after(31 + NOT_NOW.as_secs(), 31), 1, "a minute later it comes all the same");
}

#[test]
fn the_window_of_an_opening_makes_room_for_a_question_and_comes_back() {
    let made =
        |allows, lets| Made { stays: true, question: AtomicU64::new(10), allows, lets, ..Made::default() };
    let comes = |macos: Made| {
        let folder = Folder::new();
        let allows = Allows::new(macos, folder.0.clone());
        opened(&allows);
        let made = &allows.macos;
        (made.windows.load(SeqCst), made.now.load(SeqCst), made.question.load(SeqCst))
    };
    // It is back until they have allowed it, or until the five minutes are over in all.
    assert_eq!(comes(made(Some(100), None)), (2, 100, 0));
    assert_eq!(comes(made(None, None)), (2, STAYS.as_secs() + 1, 0));
    // Also if nothing is missing: it has the button to stop.
    assert_eq!(comes(made(Some(0), Some(Allowed::All))), (2, STAYS.as_secs() + 1, 0));
}

#[test]
fn openings_dont_pile_up() {
    let folder = Folder::new();
    let allows = Allows::new(Made { stays: true, not_now: Some(1), ..Made::default() }, folder.0.clone());
    let first = lock(&allows.opening);
    std::thread::scope(|all| {
        all.spawn(|| opened(&allows));
    });
    assert_eq!(allows.macos.windows.load(SeqCst), 0);
    drop(first);
    opened(&allows);
    assert_eq!(allows.macos.windows.load(SeqCst), 1);
}

#[test]
fn a_not_now_that_comes_in_between_does_no_harm() {
    let folder = Folder::new();
    let allows = Allows::new(Made { stays: true, ..Made::default() }, folder.0.clone());
    *lock(&allows.not_now) = Some(Duration::from_secs(5));
    opened(&allows);
    assert_eq!(allows.macos.windows.load(SeqCst), 0);
}

/// It made room for an agent's window about the same app, and they said "Not Now" there. That one has no button to stop agents.
#[test]
fn a_not_now_in_the_window_of_an_agent_isnt_one_to_the_opening() {
    let folder = Folder::new();
    let macos = Made { stays: true, question: AtomicU64::new(10), ..Made::default() };
    let allows = Arc::new(Allows::new(macos, folder.0.clone()));
    allows.macos.theirs.set(Arc::downgrade(&allows)).unwrap();
    opened(&allows);
    assert_eq!((allows.macos.windows.load(SeqCst), allows.macos.now.load(SeqCst)), (2, STAYS.as_secs() + 1));
}

/// Whatever is missing, and whether or not the stop key works.
#[test]
fn its_button_stops_the_agents_and_lets_them_go_on() {
    for lets in [Allowed::Nothing, Allowed::Chosen, Allowed::All] {
        let also = Mutex::new(vec![(), ()]);
        let made = Made { stays: true, lets: Some(lets), also, not_now: Some(5), ..Made::default() };
        let (folder, theirs) =
            (Folder::new(), Theirs { lost: Some("The key is lost."), ..Theirs::default() });
        let allows = Allows::new(made, folder.0.clone());
        allows.opened(&theirs);
        let said = lock(&allows.macos.said).clone();
        assert_eq!(said[1..4], ["Stop agents", "Third Hand is stopped", "Let agents go on"], "{lets:?}");
        assert!(said[0] == said[4] && said.len() == 5 && !theirs.stopped(), "{said:?}");
        // They hear of the key where it says how to stop agents without it.
        let words = lock(&allows.macos.words);
        let lost: Vec<_> = words.iter().map(|w| w.starts_with("The key is lost.\n\n")).collect();
        assert_eq!(lost, [true, false, true]);
    }
}

/// While the stop key is gone this window is the way to stop them, just when they ask all the time.
#[test]
fn agents_that_ask_without_end_dont_keep_the_button_away() {
    for (up, focus, needs) in [(false, None, 12), (true, None, 12), (false, Some(5), 60)] {
        let made =
            Made { stays: true, up, turn: 20, lets: Some(Allowed::All), allows: Some(0), ..Made::default() };
        let made = Made { question: AtomicU64::new(21), endless: true, focus, needs, ..made };
        let (folder, theirs) = (Folder::new(), Theirs::default());
        let allows = Allows::new(Made { also: Mutex::new(vec![()]), ..made }, folder.0.clone());
        allows.opened(&theirs);
        assert!(
            theirs.stopped() && lock(&allows.macos.said).contains(&"Stop agents".into()),
            "{up} {focus:?}"
        );
    }
}

/// Whoever reads only the heading has to learn it too. The window is open already, so it doesn't send them there.
#[test]
fn a_lost_stop_key_is_in_the_heading_unless_a_permission_is_missing() {
    let nothing = "Third Hand needs your permission to use apps on this Mac";
    for (lost, lets, heading) in [
        (TAKEN, Allowed::All, "The stop key doesn't work"),
        (UNKNOWN, Allowed::Chosen, "The stop key may not work"),
        (TAKEN, Allowed::Nothing, nothing),
    ] {
        let made = Made { lets: Some(lets), not_now: Some(5), stays: true, ..Made::default() };
        let (folder, theirs) = (Folder::new(), Theirs { lost: Some(lost), ..Theirs::default() });
        let allows = Allows::new(made, folder.0.clone());
        allows.opened(&theirs);
        let (said, words) = (lock(&allows.macos.said), lock(&allows.macos.words));
        assert_eq!(said[0], heading);
        assert!(words[0].starts_with("Control-Option-Escape "), "{words:?}");
        assert!(words[0].contains(". Press Stop agents below.\n\n"), "{words:?}");
        assert!(!words[0].contains("Open Third Hand"), "{words:?}");
        // Under that heading "it" would be the key, or the app that has it.
        assert!(!words[0].contains("lets it"), "{words:?}");
    }
}

/// Five minutes are the most otherwise.
#[test]
fn while_the_stop_key_is_gone_it_comes_back_until_they_close_it() {
    let after = 2 * STAYS.as_secs() + 40;
    let made = Made { stays: true, lets: Some(Allowed::All), allows: Some(0), ..Made::default() };
    let (folder, theirs) = (Folder::new(), Theirs { lost: Some("Gone."), ..Theirs::default() });
    let allows = Allows::new(Made { not_now: Some(after), ..made }, folder.0.clone());
    allows.opened(&theirs);
    assert_eq!((allows.macos.windows.load(SeqCst), allows.macos.now.load(SeqCst)), (3, after));
    assert_eq!(allows.macos.sounds.load(SeqCst), 1, "not every five minutes in an empty room");
}

/// A program can do that, until somebody presses the wrong button.
#[test]
fn a_program_doesnt_get_them_to_go_on_by_opening_it_again_and_again() {
    let (folder, theirs) = (Folder::new(), Theirs { stopped: Mutex::new(true), ..Theirs::default() });
    let allows = Allows::new(Made { not_now: Some(5), ..Made::default() }, folder.0.clone());
    allows.macos.touched.store(5, SeqCst);
    allows.macos.now.store(5, SeqCst);
    for _ in 0..50 {
        allows.opened(&theirs);
        allows.macos.now.fetch_add(1, SeqCst);
    }
    assert_eq!(*lock(&allows.macos.said), ["Third Hand is stopped"]);
    assert!(lock(&allows.macos.words)[0].contains("If you didn't open Third Hand just now, press OK."));
    // The person, who touches the Mac for it.
    allows.macos.touched.store(allows.macos.now.load(SeqCst), SeqCst);
    allows.opened(&theirs);
    assert_eq!(allows.macos.windows.load(SeqCst), 2);
}

#[test]
fn it_says_so_if_they_are_stopped_while_it_is_up() {
    let made = Made { stays: true, lets: Some(Allowed::All), allows: Some(0), ..Made::default() };
    let folder = Folder::new();
    let allows = Allows::new(made, folder.0.clone());
    allows.opened(&Theirs { key: Some((30, &allows.macos)), ..Theirs::default() });
    assert_eq!(*lock(&allows.macos.said), ["Third Hand is ready", "Third Hand is stopped"]);
}
