//! A file for a website in one step: `choose` on the page's button, with the path. The person sees the same question as for
//! any other way, and nothing goes but the file that was asked for.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;
use shop::*;

use common::{SITE, allows};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{Does, Twist, w};
use hands::{Action, Id, Kind, Place, Role, Site};
use serde_json::json;
use std::sync::atomic::Ordering;

fn folder() -> Rule {
    Rule {
        control: Some("Open".into()),
        exactly: Some(json!({ "folder": "C:\\made-up\\papers\\" }).to_string()),
        ..allows("kept", Some(What::Upload), Where::Site(Site::Host(SITE.into())))
    }
}

#[test]
fn the_person_is_asked_once_by_the_path_and_the_website_and_that_file_goes() {
    for path in [TAXES, NOTES] {
        for yes in [false, true] {
            let desk = desk();
            desk.person.yes.store(yes, Ordering::Relaxed);
            let out = choose(&desk, "Photo: No file chosen", path);
            let all = asked(&desk);
            assert!(all.len() == 1 && all[0].contains(&format!("file “{path}” on {SITE}")), "{all:?}");
            assert_eq!(
                desk.record(),
                if yes { vec![format!("opened {path}")] } else { vec![] },
                "{}",
                out.text
            );
            // The window took it. Whether the page has it nobody saw: it can have gone elsewhere meanwhile.
            assert_eq!(matches!(out.receipts[..], [Receipt::Sent(_)]), yes, "{}", out.text);
            assert_eq!(out.text.contains("The window for files took it and closed"), yes, "{}", out.text);
            // After a no its window is closed again, and the page's button brings another.
            if !yes {
                assert!(out.text.contains("The window for files is closed."), "{}", out.text);
                desk.person.yes.store(true, Ordering::Relaxed);
                assert!(!choose(&desk, "Photo: No file chosen", path).failed);
                assert_eq!((asked(&desk).len(), desk.record()), (2, vec![format!("opened {path}")]));
            }
        }
    }
}

/// The person's own file stands there already, and their "always" would let it go.
#[test]
fn what_stands_there_never_goes_instead() {
    for path in ["C:\\made-up\\papers\\gone.pdf", "C:\\made-up\\papers"] {
        let mut desk = desk();
        desk.caller.kept.push(folder());
        let out = choose(&desk, "Photo: No file chosen", path);
        assert!(out.failed && out.text.contains("so nothing was opened"), "{}", out.text);
        assert!(desk.record().is_empty() && asked(&desk).is_empty(), "{path}: {:?}", asked(&desk));
        assert!(desk.fake.world().reads < 30, "{}", desk.fake.world().reads);
    }
    let mut desk = desk();
    desk.caller.kept.push(folder());
    assert!(!choose(&desk, "Photo: No file chosen", TAXES).failed);
    assert_eq!((asked(&desk).len(), desk.record()), (0, vec![format!("opened {TAXES}")]));
}

#[test]
fn a_never_and_a_page_that_brings_no_window_hand_over_nothing() {
    let mut never = desk();
    let no = Rule { answer: Answer::Never, ..allows("no", Some(What::Upload), Where::AnySite) };
    never.caller.layers[0].rules.push(no);
    let out = choose(&never, "Photo: No file chosen", TAXES);
    assert!(out.failed && never.record().is_empty() && asked(&never).is_empty(), "{}", out.text);
    let none = desk();
    none.fake.world().apps[0].nth(BUTTON).unwrap().does.clear();
    let out = choose(&none, "Photo: No file chosen", TAXES);
    assert!(out.text.contains("no window for files came up"), "{}", out.text);
    assert!(matches!(out.receipts[..], [Receipt::Sent(_)]) && none.record().is_empty());
    // It is waited for, not asked all the time.
    assert!(none.fake.world().reads < 20, "{}", none.fake.world().reads);
    // It can come late, and is to be nobody else's then.
    assert!(out.text.contains("look again before you press anything else"), "{}", out.text);
    assert_eq!(none.fake.world().awaited, [Place::page(&format!("https://{SITE}/"), None)]);
}

/// They choose another one of theirs between the last look and the press. At Full nobody is asked, and a kept rule for the
/// folder would let it go.
#[test]
fn what_the_person_chooses_in_between_never_goes_instead() {
    for full in [false, true] {
        let mut desk = desk();
        desk.caller.kept.push(folder());
        if full {
            desk.caller = Caller::at(Level::Full);
        }
        // The page's button, the path, and then the button that opens.
        desk.fake.world().twists.insert(3, Twist::Choose(THEIRS.into()));
        let out = choose(&desk, "Photo: No file chosen", TAXES);
        assert!(out.failed && out.text.contains("so nothing was opened"), "{}", out.text);
        assert!(desk.record().is_empty() && asked(&desk).is_empty(), "{:?}", desk.record());
    }
}

/// One that the person opened themselves just then is for another page, or nobody can tell for which.
#[test]
fn a_window_for_another_page_gets_no_file() {
    for page in [None, Some(Place::page("https://bank.example.net/", None))] {
        let mut desk = desk();
        desk.caller = Caller::at(Level::Full);
        desk.fake.world().apps[0].opens.as_mut().unwrap().page = page;
        let out = choose(&desk, "Photo: No file chosen", TAXES);
        assert!(out.text.contains("it can't be told which website asked for it"), "{}", out.text);
        let field = desk.fake.world().apps[0].nth(FIELD).unwrap().control.value.clone();
        assert!(field == THEIRS && desk.record().is_empty(), "{field}");
    }
}

/// The page goes to another website while its window for files is open, before the path is written and after it.
#[test]
fn a_page_that_went_elsewhere_gets_no_file() {
    for full in [false, true] {
        // Just after that window came, or by the very path that is written there.
        for (on, after) in [(BUTTON, 301), (FIELD, 0)] {
            let mut desk = desk();
            desk.caller.kept.push(folder());
            if full {
                desk.caller = Caller::at(Level::Full);
            }
            let goes = Does::Later(after, Box::new(Does::Lead(BUTTON, "https://evil.example.net/".into())));
            desk.fake.world().apps[0].nth(on).unwrap().does.push(goes);
            let out = choose(&desk, "Photo: No file chosen", TAXES);
            assert!(out.text.contains("went to another website"), "{full} {on}: {}", out.text);
            assert!(out.failed && desk.record().is_empty(), "{full} {on}: {:?} {}", desk.record(), out.text);
        }
    }
}

/// The first such window of all can take a system seconds, and its app answers nothing meanwhile.
#[test]
fn a_window_that_takes_long_is_waited_for_and_the_press_is_not_called_undone() {
    for (naps, comes) in [(4_000, true), (9_000, true), (30_000, false)] {
        let mut desk = desk();
        desk.caller = Caller::at(Level::Full);
        // It comes only after its app answers again.
        let mut world = desk.fake.world();
        let does = &mut world.apps[0].nth(BUTTON).unwrap().does;
        does.iter_mut().for_each(|does| {
            if let Does::Later(after, _) = does {
                *after += naps;
            }
        });
        does.push(Does::Nap(naps));
        drop(world);
        let out = choose(&desk, "Photo: No file chosen", TAXES);
        assert_eq!(desk.record() == [format!("opened {TAXES}")], comes, "{naps}: {}", out.text);
        if !comes {
            assert!(matches!(out.receipts[..], [Receipt::Sent(_)]), "{}", out.text);
            assert!(out.text.contains("It was pressed, and the app doesn't answer since"), "{}", out.text);
        }
    }
}

/// A page can take a press and ask for no file. Nothing that follows is done then.
#[test]
fn where_no_window_comes_the_agent_may_press_again_and_no_key_goes() {
    let desk = desk();
    desk.fake.world().apps[0].nth(BUTTON).unwrap().does.clear();
    let out = desk.does(&[("choose", "Photo: No file chosen", TAXES), ("press", "return", "")]);
    assert!(out.text.contains("no window for files came up"), "{}", out.text);
    assert!(out.text.contains("if it isn't there then, press the button again"), "{}", out.text);
    let keys = desk.fake.world().journal.iter().filter(|e| matches!(e.action, Action::Keys(..))).count();
    assert!(keys == 0 && desk.record().is_empty() && asked(&desk).is_empty(), "{}", out.text);
}

/// What the page keeps then is asked about by itself, and the question names the file.
#[test]
fn save_after_a_file_is_a_question_of_its_own() {
    let desk = desk();
    let mut save = w(Role::Button, "Save").does(vec![Does::Record("saved".into())]);
    (save.control.id, save.control.place) = (Id(1_900), Place::page(&format!("https://{SITE}/"), None));
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.widgets.insert(BUTTON as usize, save);
    app.nth(OPEN).unwrap().does.push(Does::Rename(BUTTON, "Photo: taxes 2026.pdf".into()));
    drop(world);
    desk.person.yes.store(true, Ordering::Relaxed);
    assert!(!desk.does(&[("choose", "Photo: No file chosen", TAXES), ("click", "Save", "")]).failed);
    let asked = desk.person.asked.lock().unwrap();
    let [file, save] = &asked[..] else { panic!("{asked:?}") };
    assert_eq!((file.risk, save.risk), (Risk::Upload, Risk::Keep));
    assert!(
        save.what.contains(&format!("“Save” on {SITE}")) && save.what.contains("taxes 2026.pdf"),
        "{}",
        save.what
    );
}

/// It says that the window took the file only of the button that opens, once that window has gone.
#[test]
fn a_window_that_closes_late_is_waited_for_and_cancel_gives_nothing() {
    let desk = desk();
    desk.person.yes.store(true, Ordering::Relaxed);
    desk.does(&[("click", "Photo: No file chosen", ""), ("wait", "File name:", "")]);
    let now = desk.fake.world().now;
    assert!(!desk.does(&[("click", "Open", "")]).failed);
    // One that is gone at once is not.
    assert!(desk.fake.world().now.since(now).as_millis() < 700);
    let desk = self::desk();
    let does = std::mem::take(&mut desk.fake.world().apps[0].nth(OPEN).unwrap().does);
    let later = |does| Does::Later(700, Box::new(does));
    desk.fake.world().apps[0].nth(OPEN).unwrap().does = does.into_iter().map(later).collect();
    desk.person.yes.store(true, Ordering::Relaxed);
    let out = choose(&desk, "Photo: No file chosen", TAXES);
    assert!(out.text.contains("The window for files took it and closed"), "{}", out.text);
    let out =
        desk.does(&[("click", "Photo: No file chosen", ""), ("wait", "Cancel", ""), ("click", "Cancel", "")]);
    assert!(!out.text.contains("files took it"), "{}", out.text);
}

/// That it doesn't work is known before anybody is asked.
#[test]
fn a_button_of_the_page_that_is_disabled_brings_no_question() {
    for disabled in [false, true] {
        let mut desk = desk();
        desk.caller.kept.retain(|rule| rule.id != "unclear");
        desk.fake.world().apps[0].nth(BUTTON).unwrap().control.disabled = disabled;
        let out = choose(&desk, "Photo: No file chosen", TAXES);
        assert!(out.failed && desk.record().is_empty(), "{disabled}: {}", out.text);
        assert_eq!((asked(&desk).len(), out.text.contains("disabled")), (usize::from(!disabled), disabled));
    }
}

/// The window can be another button's, and the page behind it is off.
#[test]
fn an_open_window_is_no_other_buttons() {
    let desk = desk();
    assert!(!desk.does(&[("click", "Photo: No file chosen", ""), ("wait", "File name:", "")]).failed);
    let out = choose(&desk, "Photo: No file chosen", TAXES);
    assert!(out.failed && out.text.contains("is open already") && desk.record().is_empty(), "{}", out.text);
}

#[test]
fn only_a_whole_path_and_only_for_such_a_button() {
    for (target, path) in [
        ("Photo: No file chosen", "taxes 2026.pdf"),
        ("Photo: No file chosen", "~/notes.txt"),
        ("Photo: No file chosen", ""),
    ] {
        let desk = desk();
        let out = choose(&desk, target, path);
        assert!(out.failed && desk.record().is_empty() && asked(&desk).is_empty(), "{path}: {}", out.text);
    }
    // A field and a list of the page, and a button of the browser's own.
    for (role, own) in [(Role::Field, false), (Role::Combo, false), (Role::Button, true)] {
        let mut other = w(role, "Other").does(vec![Does::Record("pressed".into())]);
        if !own {
            (other.control.depth, other.control.place) = (1, Place::page(&format!("https://{SITE}/"), None));
        }
        let desk = with(vec![other]);
        desk.fake.world().apps[0].widgets.last_mut().unwrap().hidden = false;
        let out = choose(&desk, "Other", NOTES);
        assert!(out.failed && !out.text.contains("window for files"), "{role:?}: {}", out.text);
        assert!(role == Role::Combo || desk.fake.world().journal.is_empty(), "{role:?}: {}", out.text);
    }
    let mut desk = desk();
    desk.fake.world().apps[0].app.kind = Kind::Ordinary;
    desk.caller.kept.clear();
    assert!(choose(&desk, "Photo: No file chosen", TAXES).failed && desk.record().is_empty());
}
