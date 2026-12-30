//! One question for a page's button and the file that it is pressed for, where the platform brings its window to a file: what
//! that question says, which buttons may have one, and what the yes is for.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;

use common::{Desk, SITE, allows, may};
use engine::guard::{Ask, Question, Said};
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Outcome};
use hands::fake::{Does, Twist, w};
use hands::{Action, Id, Place, Role, Site};
use serde_json::json;
use shop::{BUTTON, DIALOG, FIELD, OPEN, THEIRS, asked, desk};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const PHOTO: &str = "Photo: No file chosen";
const CANCEL: u64 = 8;

/// A real file, and the way to it through a link to its folder. All of it goes with this.
struct Made {
    at: PathBuf,
    real: String,
    way: String,
}

impl Made {
    fn new() -> Made {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("together-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let at = std::env::temp_dir().join(name);
        std::fs::create_dir_all(at.join("real")).unwrap();
        let at = at.canonicalize().unwrap();
        std::fs::write(at.join("real/proof.txt"), "x").unwrap();
        std::os::unix::fs::symlink(at.join("real"), at.join("way")).unwrap();
        let path = |of: &str| at.join(of).join("proof.txt").to_str().unwrap().to_owned();
        Made { real: path("real"), way: path("way"), at }
    }

    /// The page, with the button asked about and a window that comes to a file at the third try.
    fn desk(&self) -> Desk {
        let mut desk = desk();
        desk.caller.kept.retain(|rule| rule.id != "unclear");
        desk.caller.kept.push(allows("sites", None, Where::AnySite));
        let mut world = desk.fake.world();
        let opens = world.apps[0].opens.as_mut().unwrap();
        (opens.bare, opens.way) = (true, Some(3));
        opens.disk.extend([&self.real, &self.way].map(|path| (path.clone(), self.real.clone())));
        drop(world);
        desk.person.yes.store(true, Ordering::Relaxed);
        desk
    }

    /// Whatever comes of it, the agent doesn't hear where its path leads.
    fn choose(&self, desk: &Desk) -> Outcome {
        let out = desk.does(&[("choose", PHOTO, &self.way)]);
        assert!(!out.text.contains(&self.real), "{}", out.text);
        out
    }

    fn folder(&self, button: &str) -> Rule {
        let folder = self.at.join("real/").to_str().unwrap().to_owned();
        Rule {
            control: Some(button.into()),
            exactly: Some(json!({ "folder": folder }).to_string()),
            ..allows("folder", Some(What::Upload), Where::Site(Site::Host(SITE.into())))
        }
    }

    fn both(&self) -> String {
        format!(", and give the website the file “{}”", self.real)
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.at);
    }
}

fn never(what: What) -> Rule {
    Rule { answer: Answer::Never, ..allows("no", Some(what), Where::AnySite) }
}

/// How often this control was pressed.
fn presses(desk: &Desk, n: u64) -> usize {
    let its = |a: &Action| matches!(a, Action::Press(c) if c.id.0 == 1_000 + n);
    desk.fake.world().journal.iter().filter(|e| its(&e.action)).count()
}

fn is_open(desk: &Desk) -> bool {
    !desk.fake.world().apps[0].nth(DIALOG).unwrap().hidden
}

#[test]
fn one_question_is_about_the_button_and_the_file_and_the_file_goes() {
    let made = Made::new();
    let desk = made.desk();
    let out = made.choose(&desk);
    assert!(!out.failed && out.text.contains("The window for files took it and closed"), "{}", out.text);
    // What went along is told by the path that the agent gave.
    assert!(out.text.contains(&format!("file “{}”", made.way)), "{}", out.text);
    assert_eq!(desk.record(), [format!("opened {}", made.way)]);
    let all = desk.person.asked.lock().unwrap();
    let [one] = &all[..] else { panic!("{all:?}") };
    let begins = format!("click “{PHOTO}” on {SITE}{}", made.both());
    assert!(one.what.starts_with(&begins) && one.first.starts_with(&begins), "{}", one.what);
    assert_eq!(one.risk, Risk::Unclear);
    assert!((&one.always, &one.for_job, &one.never) == (&None, &None, &None), "{one:?}");
    assert_eq!(one.each_time, Some("it does more than one thing"));
}

#[test]
fn a_button_that_is_called_after_giving_files_says_which_one_too() {
    let made = Made::new();
    let desk = made.desk();
    desk.fake.world().apps[0].nth(BUTTON).unwrap().control.label = "Attach file".into();
    let out = desk.does(&[("choose", "Attach file", &made.way)]);
    let all = asked(&desk);
    assert!(all.len() == 1 && all[0].starts_with(&format!("click “Attach file” on {SITE}{}", made.both())));
    assert!(!all[0].contains("can't be told which"), "{all:?}");
    assert_eq!(desk.record(), [format!("opened {}", made.way)], "{}", out.text);
}

/// In a frame it is the frame's website that gets the file.
#[test]
fn the_website_is_that_of_the_frame_with_the_button() {
    let made = Made::new();
    let desk = made.desk();
    let around = Place::page(&format!("https://{SITE}/"), None);
    let frame = Place::page("https://frame.example.net/", Some(&around));
    let mut world = desk.fake.world();
    world.apps[0].nth(BUTTON).unwrap().control.place = frame.clone();
    world.apps[0].opens.as_mut().unwrap().page = Some(frame);
    drop(world);
    let out = made.choose(&desk);
    let all = asked(&desk);
    let said = format!("on frame.example.net, in {SITE}{}", made.both());
    assert!(all.len() == 1 && all[0].contains(&said), "{all:?}");
    assert_eq!(desk.record().len(), 1, "{}", out.text);
}

/// Nothing is pressed, and the words are the same whether the question named the file or the file couldn't be told.
#[test]
fn a_no_presses_nothing_and_does_not_say_what_was_asked() {
    let made = Made::new();
    let mut answers = Vec::new();
    // Both, the button alone as the file isn't there, and the file alone.
    for (there, button) in [(true, false), (false, false), (true, true)] {
        let mut desk = made.desk();
        desk.person.yes.store(false, Ordering::Relaxed);
        if button {
            desk.caller.kept.push(allows("b", Some(What::Unclear), Where::Site(Site::Host(SITE.into()))));
        }
        let path = if there { made.way.clone() } else { made.way.replace("proof", "prove") };
        let out = desk.does(&[("choose", PHOTO, &path)]);
        assert_eq!(presses(&desk, BUTTON), usize::from(button), "{}", out.text);
        assert_eq!(asked(&desk)[0].contains(&made.real), there, "{:?}", asked(&desk));
        assert!(out.failed && desk.record().is_empty() && !is_open(&desk), "{}", out.text);
        let first = out.text.lines().take(2).collect::<Vec<_>>().join("\n").replace("prove", "proof");
        assert!(!out.text.contains("asked: ") && !out.text.contains(&made.real), "{}", out.text);
        answers.push(first);
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:#?}");
}

#[test]
fn a_never_to_either_refuses_before_anything_is_pressed() {
    let made = Made::new();
    for (what, there) in [(What::Upload, true), (What::Upload, false), (What::Unclear, true)] {
        for full in [false, true] {
            let mut desk = made.desk();
            if full {
                desk.caller = Caller::at(Level::Full);
            }
            desk.caller.layers[0].rules.push(never(what));
            let path = if there { &made.way } else { "/made-up/gone.txt" };
            let out = desk.does(&[("choose", PHOTO, path)]);
            assert!(out.failed && desk.fake.world().journal.is_empty(), "{what:?} {there}: {}", out.text);
            assert!(asked(&desk).is_empty(), "{what:?} {there}: {:?}", asked(&desk));
        }
    }
}

/// What a rule allows already isn't asked about once more, and a rule for a folder needn't know what the button is called.
#[test]
fn where_a_rule_allows_one_only_the_other_is_asked() {
    let made = Made::new();
    let mut desk = made.desk();
    desk.caller.kept.push(made.folder("Open"));
    let out = made.choose(&desk);
    let all = asked(&desk);
    assert!(all.len() == 1 && !all[0].contains("the file"), "{all:?}");
    assert_eq!(desk.record().len(), 1, "{}", out.text);
    let mut desk = made.desk();
    desk.caller.kept.push(allows("b", Some(What::Unclear), Where::Site(Site::Host(SITE.into()))));
    let out = made.choose(&desk);
    let all = asked(&desk);
    assert!(all.len() == 1 && all[0].contains(&made.real) && !all[0].contains("click"), "{all:?}");
    assert_eq!(desk.record().len(), 1, "{}", out.text);
    let mut desk = made.desk();
    desk.caller = Caller::at(Level::Full);
    let out = made.choose(&desk);
    assert!(asked(&desk).is_empty() && desk.record().len() == 1, "{}", out.text);
}

/// It could do more than ask for a file, so what it does is a question of its own, and the file is one after it.
#[test]
fn a_button_that_is_called_after_a_deed_has_a_question_of_its_own() {
    let made = Made::new();
    for name in [
        "Submit",
        "Send",
        "Photo, send to all",
        "Pay and upload",
        "Upload for $5",
        "Upload and delete the old one",
        "Confirm photo",
        "Accept and attach",
        "Apply",
        "Create",
        "Yes",
        "OK",
    ] {
        let desk = made.desk();
        desk.fake.world().apps[0].nth(BUTTON).unwrap().control.label = name.into();
        let out = desk.does(&[("choose", name, &made.way)]);
        let all = asked(&desk);
        assert!(!all[0].contains(&made.real), "{name}: {all:?}");
        assert!(all.iter().filter(|q| q.contains(&made.real)).count() == all.len() - 1, "{name}: {all:?}");
        assert!(!out.text.contains(&made.real), "{name}: {}", out.text);
    }
    // The agent itself calls it risky.
    let desk = made.desk();
    desk.act("Browser", &json!([{ "do": "choose", "target": PHOTO, "text": made.way, "risky": true }]));
    assert!(!asked(&desk)[0].contains(&made.real), "{:?}", asked(&desk));
}

/// Somebody who says yes, and as they do something happens.
struct Then<'a>(&'a (dyn Fn() + Sync), Mutex<Vec<String>>);

impl Ask for Then<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.what.clone());
        self.0();
        Said::Once
    }
}

#[test]
fn another_file_put_in_its_place_after_the_yes_does_not_go() {
    let made = Made::new();
    let desk = made.desk();
    let swap = || {
        // Another number for sure: the old one is there until the new one has its own.
        std::fs::write(made.at.join("new"), "y").unwrap();
        std::fs::rename(made.at.join("new"), &made.real).unwrap();
    };
    let person = Then(&swap, Mutex::default());
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let out =
        desk.engine.act(&call, "Browser", &json!([{ "do": "choose", "target": PHOTO, "text": made.way }]));
    assert!(
        out.failed && out.text.contains("The file has changed since the person was asked"),
        "{}",
        out.text
    );
    assert!(out.text.contains("The page's button was pressed"), "{}", out.text);
    assert!(out.text.contains("Its window for files is closed"), "{}", out.text);
    assert!(desk.record().is_empty() && !is_open(&desk) && !out.text.contains(&made.real), "{}", out.text);
    assert_eq!(person.1.into_inner().unwrap().len(), 1);
}

/// The one they said yes to, and nothing that they choose themselves meanwhile. What they have chosen stays there.
#[test]
fn what_the_person_chooses_before_the_press_does_not_go_and_their_window_stays() {
    let made = Made::new();
    let desk = made.desk();
    // The page's button, the way to the file, and then the button that opens.
    desk.fake.world().twists.insert(5, Twist::Choose(shop::NOTES.into()));
    let out = made.choose(&desk);
    assert!(out.failed && out.text.contains("so nothing was opened"), "{}", out.text);
    assert!(out.text.contains("Its window for files is still open"), "{}", out.text);
    assert!(desk.record().is_empty() && is_open(&desk) && asked(&desk).len() == 1, "{:?}", asked(&desk));
}

#[test]
fn a_window_that_another_page_asked_for_gets_nothing() {
    let made = Made::new();
    for page in [None, Some(Place::page("https://bank.example.net/", None))] {
        let desk = made.desk();
        desk.fake.world().apps[0].opens.as_mut().unwrap().page = page;
        let out = made.choose(&desk);
        assert!(out.text.contains("it can't be told which website asked for it"), "{}", out.text);
        let field = desk.fake.world().apps[0].nth(FIELD).unwrap().control.value.clone();
        assert!(field == THEIRS && desk.record().is_empty() && asked(&desk).len() == 1, "{field}");
        // Whose it is isn't known, so it is left alone.
        assert!(is_open(&desk) && presses(&desk, CANCEL) == 0, "{}", out.text);
    }
}

#[test]
fn the_yes_is_for_one_press() {
    let made = Made::new();
    let desk = made.desk();
    // The press that opens is lost, and the window stays with that file in it.
    desk.fake.world().twists.insert(5, Twist::Drop);
    let out = desk.act(
        "Browser",
        &json!([{ "do": "choose", "target": PHOTO, "text": made.way }, { "do": "click", "target": "Open" }]),
    );
    if asked(&desk).len() == 1 {
        // The list ended with the step that nothing came of.
        assert!(!desk.does(&[("click", "Open", "")]).failed, "{}", out.text);
    }
    let all = asked(&desk);
    assert!(all.len() == 2 && all[1].contains(&made.real), "{all:?} {}", out.text);
}

#[test]
fn a_file_that_the_window_is_not_brought_to_is_given_up_and_the_window_closed() {
    let made = Made::new();
    for (closes, theirs) in [(true, false), (false, false), (true, true)] {
        let desk = made.desk();
        let mut world = desk.fake.world();
        world.apps[0].opens.as_mut().unwrap().way = Some(usize::MAX);
        if !closes {
            world.apps[0].nth(CANCEL).unwrap().does.clear();
        }
        world.front = Some(if theirs { 1 } else { 99 });
        drop(world);
        let began = desk.fake.world().now;
        let out = made.choose(&desk);
        let took = desk.fake.world().now.since(began).as_secs();
        assert!((20..25).contains(&took), "{took} s");
        assert!(out.failed && out.text.contains("couldn't be brought to that file"), "{}", out.text);
        assert!(out.text.contains("The page's button was pressed"), "{}", out.text);
        let shut = closes && !theirs;
        let (yes, no) = ("Its window for files is closed", "Its window for files is still open");
        assert!(out.text.contains(if shut { yes } else { no }), "{closes} {theirs}: {}", out.text);
        assert_eq!((is_open(&desk), presses(&desk, CANCEL)), (!shut, usize::from(!theirs)), "{}", out.text);
        assert!(!shut || !out.text.contains("Downloads") && !out.text.contains("taxes 2026.pdf"));
        assert!(desk.record().is_empty() && asked(&desk).len() == 1, "{:?}", asked(&desk));
    }
}

/// A page can have a button of that name too, and that is no part of the window.
#[test]
fn the_window_is_closed_by_its_own_button() {
    let made = Made::new();
    let desk = made.desk();
    let mut other = w(Role::Button, "Cancel").does(vec![Does::Record("cancelled an order".into())]);
    (other.control.id, other.control.depth) = (Id(1_900), 1);
    other.control.place = Place::page(&format!("https://{SITE}/"), None);
    let mut world = desk.fake.world();
    world.apps[0].opens.as_mut().unwrap().way = Some(usize::MAX);
    world.apps[0].widgets.insert(BUTTON as usize, other);
    drop(world);
    let out = made.choose(&desk);
    assert!(out.text.contains("Its window for files is closed"), "{}", out.text);
    assert!(presses(&desk, CANCEL) == 1 && desk.record().is_empty(), "{:?}", desk.record());
}

/// After a stop nothing is done, that neither. The answer says what was, and that the window can be there still.
#[test]
fn a_stop_on_the_way_leaves_the_window_and_says_so() {
    let made = Made::new();
    let desk = made.desk();
    desk.fake.world().apps[0].opens.as_mut().unwrap().way = Some(usize::MAX);
    let ends = desk.fake.world().now + std::time::Duration::from_secs(5);
    let over = || desk.fake.world().now > ends;
    let call = Call { caller: desk.caller.clone(), person: &desk.person, cancelled: &over };
    let out =
        desk.engine.act(&call, "Browser", &json!([{ "do": "choose", "target": PHOTO, "text": made.way }]));
    assert!(out.failed && out.text.contains("The page's button was pressed"), "{}", out.text);
    assert!(out.text.contains("Its window for files can still be open"), "{}", out.text);
    assert!(presses(&desk, CANCEL) == 0 && desk.record().is_empty(), "{}", out.text);
}

/// Where the platform doesn't bring its window to a file, all is as it was.
#[test]
fn without_the_platform_each_is_asked_about_by_itself() {
    let made = Made::new();
    let desk = made.desk();
    desk.fake.world().apps[0].opens.as_mut().unwrap().way = None;
    let out = made.choose(&desk);
    assert!(out.text.contains("so the file is chosen by its rows") && is_open(&desk), "{}", out.text);
    assert!(asked(&desk).len() == 1 && !asked(&desk)[0].contains("the file"), "{:?}", asked(&desk));
    // Nor does one who may only send there, and give nothing.
    let mut desk = made.desk();
    desk.caller = may("Browser", &[What::Send]);
    let _ = made.choose(&desk);
    assert!(asked(&desk)[0].contains(&made.real), "{:?}", asked(&desk));
    assert_eq!(presses(&desk, OPEN), 1);
}
