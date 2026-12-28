//! A file for a website in one step: `choose` on the page's button, with the path. The person sees the same question as for
//! any other way, and nothing goes but the file that was asked for.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, SITE, allows};
use engine::rules::{Answer, Rule, What, Where};
use engine::{Outcome, receipt::Receipt};
use hands::fake::{Does, FakeApp, Opens, Widget, w};
use hands::{Kind, Place, Role, Site};
use serde_json::json;
use std::sync::atomic::Ordering;

const TAXES: &str = "C:\\made-up\\papers\\taxes 2026.pdf";
const NOTES: &str = "/made-up/papers/notes.txt";
const THEIRS: &str = "C:\\made-up\\papers\\diary.txt";
const BUTTON: u64 = 3;
const DIALOG: u64 = 4;
const FIELD: u64 = 5;
const OPEN: u64 = 7;

/// A window with a field for the name, and one that is led there folder by folder.
const WAYS: [Option<u8>; 2] = [None, Some(5)];

/// A page whose button brings up the window for files.
fn desk(goes: Option<u8>) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let page = |widget| {
        let mut widget = deep(widget, 1);
        widget.control.place = Place::page(&format!("https://{SITE}/"), None);
        widget
    };
    let all = |on| (DIALOG..=OPEN + 1).map(move |n| Does::Show(n, on));
    let shut: Vec<Does> =
        [Does::Record(format!("opened {{{FIELD}}}"))].into_iter().chain(all(false)).collect();
    let later = |does: Does| Does::Later(300, Box::new(does));
    let mut widgets = vec![
        deep(w(Role::Window, "Shop"), 0),
        page(w(Role::Page, "Shop")),
        page(w(Role::Button, "Photo: No file chosen").does(all(true).map(later).collect())),
        deep(w(Role::Dialog, "Open"), 1),
        deep(w(Role::Combo, "File name:"), 2).holds(THEIRS),
        deep(w(Role::Row, "diary.txt"), 3),
        deep(w(Role::Button, "Open"), 2).does(shut),
        deep(w(Role::Button, "Cancel"), 2).does(all(false).collect()),
    ];
    for widget in &mut widgets[3..] {
        widget.hidden = true;
    }
    let mut app = FakeApp::new(1, "Browser", widgets);
    app.app.kind = Kind::Browser;
    let disk = [TAXES, NOTES, THEIRS].map(|path| (path.to_owned(), path.to_owned())).to_vec();
    let page = Some(Place::page(&format!("https://{SITE}/"), None));
    app.opens = Some(Opens { by: (FIELD, OPEN), disk, page, goes });
    let mut desk = Desk::new(vec![app]);
    // What the page's button does is another question.
    desk.caller.kept.push(allows("unclear", Some(What::Unclear), Where::Site(Site::Host(SITE.into()))));
    desk
}

fn choose(desk: &Desk, target: &str, path: &str) -> Outcome {
    desk.does(&[("choose", target, path)])
}

fn asked(desk: &Desk) -> Vec<String> {
    desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
}

fn folder() -> Rule {
    Rule {
        control: Some("Open".into()),
        exactly: Some(json!({ "folder": "C:\\made-up\\papers\\" }).to_string()),
        ..allows("kept", Some(What::Upload), Where::Site(Site::Host(SITE.into())))
    }
}

#[test]
fn the_person_is_asked_once_by_the_path_and_the_website_and_that_file_goes() {
    for (goes, path) in WAYS.into_iter().zip([TAXES, NOTES]) {
        for yes in [false, true] {
            let desk = desk(goes);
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
            assert_eq!(matches!(out.receipts[..], [Receipt::Confirmed(_)]), yes, "{}", out.text);
            // After a no the window stays, and its button takes a file as well.
            if !yes {
                desk.person.yes.store(true, Ordering::Relaxed);
                assert!(!choose(&desk, "Open", path).failed);
                assert_eq!((asked(&desk).len(), desk.record()), (2, vec![format!("opened {path}")]));
            }
        }
    }
}

/// The person's own file stands there already, and their "always" would let it go.
#[test]
fn what_stands_there_never_goes_instead() {
    for goes in WAYS {
        for path in ["C:\\made-up\\papers\\gone.pdf", "C:\\made-up\\papers"] {
            let mut desk = desk(goes);
            desk.caller.kept.push(folder());
            let out = choose(&desk, "Photo: No file chosen", path);
            assert!(out.failed && out.text.contains("so nothing was opened"), "{}", out.text);
            assert!(desk.record().is_empty() && asked(&desk).is_empty(), "{path}: {:?}", asked(&desk));
        }
        let mut desk = desk(goes);
        desk.caller.kept.push(folder());
        assert!(!choose(&desk, "Photo: No file chosen", TAXES).failed);
        assert_eq!((asked(&desk).len(), desk.record()), (0, vec![format!("opened {TAXES}")]));
    }
}

#[test]
fn a_never_and_a_page_that_brings_no_window_hand_over_nothing() {
    for goes in WAYS {
        let mut never = desk(goes);
        let no = Rule { answer: Answer::Never, ..allows("no", Some(What::Upload), Where::AnySite) };
        never.caller.layers[0].rules.push(no);
        let out = choose(&never, "Photo: No file chosen", TAXES);
        assert!(out.failed && never.record().is_empty() && asked(&never).is_empty(), "{}", out.text);
        let none = desk(goes);
        none.fake.world().apps[0].nth(BUTTON).unwrap().does.clear();
        let out = choose(&none, "Photo: No file chosen", TAXES);
        assert!(out.text.contains("no window for files came up"), "{}", out.text);
        assert!(matches!(out.receipts[..], [Receipt::Sent(_)]) && none.record().is_empty());
    }
}

/// The window can be another button's, and the page behind it is off.
#[test]
fn an_open_window_is_no_other_buttons() {
    let desk = desk(None);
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
        let desk = desk(None);
        let out = choose(&desk, target, path);
        assert!(out.failed && desk.record().is_empty() && asked(&desk).is_empty(), "{path}: {}", out.text);
    }
    let mut desk = desk(None);
    desk.fake.world().apps[0].app.kind = Kind::Ordinary;
    desk.caller.kept.clear();
    assert!(choose(&desk, "Photo: No file chosen", TAXES).failed && desk.record().is_empty());
}
