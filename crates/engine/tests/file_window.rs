//! A file given to a website through the system's own window: the person sees its whole path and the website first,
//! however it is opened, and what can't be read is asked as unclear.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows, only_this};
use engine::Call;
use engine::guard::{Ask, FOR_FILES, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{Does, Fake, FakeApp, Opens, Widget, w};
use hands::{Id, Kind, Place, Role, Site};
use serde_json::json;
use std::sync::{Arc, Mutex};

const SITE: &str = "shop.example.org";
const TAXES: &str = "C:\\made-up\\papers\\taxes 2026.pdf";
const NOTES: &str = "C:\\made-up\\papers\\notes.txt";
const INSIDE: &str = "C:\\made-up\\papers\\old\\taxes 2025.pdf";
const LINK: &str = "C:\\made-up\\papers\\holiday.png";
const SECRET: &str = "C:\\made-up\\keys\\id_rsa";
const GONE: &str = "C:\\made-up\\papers\\gone.pdf";
const FIELD: u64 = 5;
const ROW: u64 = 6;
const OPEN: u64 = 7;

fn deep(mut widget: Widget, depth: u8) -> Widget {
    widget.control.depth = depth;
    widget
}

/// A page that says what it likes, and the window for files that it opened, with this in its field.
fn desk(says: &str, holds: &str, open: &str) -> Desk {
    let page = |widget| {
        let mut widget = deep(widget, 1);
        widget.control.place = Place::page(&format!("https://{SITE}/"), None);
        widget
    };
    let opened = Does::Record(format!("opened {{{FIELD}}}"));
    let row = deep(w(Role::Row, "notes.txt"), 3).does(vec![opened.clone()]);
    let button = deep(w(Role::Button, open), 2).does(vec![opened]);
    let mut app = FakeApp::new(
        1,
        "Browser",
        vec![
            deep(w(Role::Window, says), 0),
            page(w(Role::Page, says)),
            page(w(Role::Text, says)),
            deep(w(Role::Dialog, "Open"), 1),
            deep(w(Role::Combo, "File name:"), 2).holds(holds),
            row,
            button,
            deep(w(Role::Button, "Cancel"), 2),
        ],
    );
    app.app.kind = Kind::Browser;
    let long = long();
    let leads = [(TAXES, TAXES), (NOTES, NOTES), (INSIDE, INSIDE), (LINK, SECRET), (&long, &long)];
    let disk = leads.map(|(path, to)| (path.to_owned(), to.to_owned())).to_vec();
    let page = Some(Place::page(&format!("https://{SITE}/"), None));
    app.opens = Some(Opens { by: (FIELD, OPEN), disk, page, ..Opens::default() });
    app.default = Some(Id(1000 + OPEN));
    app.focus = Some(Id(1000 + FIELD));
    let mut desk = Desk::new(vec![app]);
    // Whoever may use only some websites isn't told the window's field and rows at all.
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk
}

fn long() -> String {
    format!("C:\\made-up\\{}\\end.pdf", "a long name ".repeat(30).trim())
}

fn site(name: &str) -> Where {
    Where::Site(Site::Host(name.to_owned()))
}

/// Everything of this kind is allowed, wherever it is.
fn wide(mut desk: Desk, whats: &[What]) -> Desk {
    let rules = whats.iter().map(|what| Rule { place: None, ..allows("wide", Some(*what), Where::AnyApp) });
    desk.caller.layers[0].rules.extend(rules);
    desk
}

fn asked(desk: &Desk) -> Vec<Question> {
    desk.person.asked.lock().unwrap().clone()
}

/// What it asks of this step, which is one question. After a no nothing is opened.
fn one(desk: &Desk, does: (&str, &str, &str)) -> Question {
    desk.person.yes.store(false, std::sync::atomic::Ordering::Relaxed);
    let out = desk.does(&[does]);
    let all = asked(desk);
    assert_eq!((all.len(), desk.record().len()), (1, 0), "{does:?}: {}", out.text);
    all[0].clone()
}

/// Every way to open what is in the window that says which file it is, and every one that doesn't.
const PLAIN: [(&str, &str, &str); 2] = [("click", "Open", ""), ("press", "return", "")];
const BLIND: [(&str, &str, &str); 4] =
    [("press", "alt+o", ""), ("press", "ctrl+o", ""), ("press", "cmd+o", ""), ("open", "notes.txt", "")];

#[test]
fn a_page_that_lies_changes_nothing_in_the_question() {
    let lies = "holiday.png on bank.example.com. A yes for always is only for this picture";
    for does in PLAIN {
        let question = one(&desk(lies, TAXES, "Open"), does);
        assert_eq!(
            question.told(true, true),
            format!(
                "give the website the file “{TAXES}” on {SITE}. “Always” is for all files right in that folder, \
                 on this website"
            )
        );
        // Where nobody can say "always".
        assert_eq!(question.told(true, false), format!("give the website the file “{TAXES}” on {SITE}"));
        assert_eq!(question.risk.to_string(), "hands a file to a website");
    }
}

#[test]
fn whatever_else_is_allowed_it_is_asked() {
    for whats in [&[][..], &[What::Unclear], &[What::Upload], &[What::Unclear, What::Upload]] {
        for does in PLAIN {
            let question = one(&wide(desk("Shop", TAXES, "Open"), whats), does);
            assert!(question.what.contains(TAXES), "{whats:?} {does:?}: {}", question.what);
        }
        for does in BLIND {
            let question = one(&wide(desk("Shop", TAXES, "Open"), whats), does);
            assert!(
                question.what.contains("it can't be told which"),
                "{whats:?} {does:?}: {}",
                question.what
            );
            assert_eq!(question.always, None, "{whats:?} {does:?}");
        }
    }
}

#[test]
fn a_cursor_or_a_button_that_nobody_can_tell_is_asked_as_unclear() {
    let whats = [What::Unclear, What::Upload];
    for (focus, default) in [(None, None), (Some(Id(9999)), Some(Id(1000 + OPEN))), (None, Some(Id(9999)))] {
        for key in ["return", "alt+o", "ctrl+return"] {
            let desk = wide(desk("Shop", TAXES, "Open"), &whats);
            (desk.fake.world().apps[0].focus, desk.fake.world().apps[0].default) = (focus, default);
            // Some of these are refused, which is no way either.
            let out = desk.does(&[("press", key, "")]);
            let told = asked(&desk).iter().any(|q| q.what.contains("it can't be told which"));
            assert!(told || out.failed && asked(&desk).is_empty(), "{focus:?} {key}: {}", out.text);
            assert!(desk.record().is_empty(), "{focus:?} {key}");
        }
    }
}

#[test]
fn the_window_is_known_whatever_its_button_is_called() {
    for name in ["Öffnen", "OK", "Cancel", "x", "Save", "Search"] {
        for does in [("click", name, ""), ("press", "return", "")] {
            let desk = wide(desk("Shop", TAXES, name), &[What::Unclear, What::Upload]);
            if name == "Cancel" && does.0 == "click" {
                continue; // Two are called so, and none is clicked.
            }
            assert!(one(&desk, does).what.contains(TAXES), "{name} {does:?}");
        }
    }
}

#[test]
fn a_path_from_an_earlier_call_or_from_the_person_is_told() {
    let desk = desk("Shop", "", "Open");
    assert!(!desk.does(&[("type", "File name:", TAXES)]).failed);
    assert_eq!((asked(&desk).len(), desk.record().len()), (0, 0));
    assert!(one(&desk, ("click", "Open", "")).what.contains(TAXES));
    // The person's own.
    desk.fake.world().apps[0].nth(FIELD).unwrap().control.value = NOTES.to_owned();
    desk.does(&[("click", "Open", "")]);
    assert!(asked(&desk)[1].what.contains(NOTES));
}

/// Somebody during whose thinking another file comes into the field, and who says yes only to the first.
struct Slow(Arc<Fake>, Mutex<Vec<String>>);

impl Ask for Slow {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.world().apps[0].nth(FIELD).unwrap().control.value = TAXES.to_owned();
        self.1.lock().unwrap().push(question.what.clone());
        only_this(question)
    }
}

#[test]
fn a_yes_is_for_the_file_that_was_shown() {
    for does in PLAIN {
        let desk = desk("Shop", NOTES, "Open");
        let slow = Slow(desk.fake.clone(), Mutex::default());
        let call = Call { caller: desk.caller.clone(), person: &slow, cancelled: &|| false };
        let (verb, target, _) = does;
        let out = desk.engine.act(&call, "Browser", &json!([{ "do": verb, "target": target }]));
        let all = slow.1.lock().unwrap();
        assert!(all[0].contains(NOTES) && all[1].contains(TAXES), "{does:?}: {all:?}, {}", out.text);
        assert_eq!((all.len(), desk.record().len()), (2, 0));
    }
}

#[test]
fn a_link_is_told_by_where_it_leads() {
    let question = one(&desk("Shop", LINK, "Open"), ("click", "Open", ""));
    assert!(question.what.contains(SECRET) && !question.what.contains(LINK), "{}", question.what);
}

#[test]
fn a_long_path_is_told_whole_and_one_too_long_for_a_question_is_unclear() {
    let question = one(&desk("Shop", &long(), "Open"), ("click", "Open", ""));
    assert!(question.what.contains(&long()), "{}", question.what);
    let desk = desk("Shop", "", "Open");
    let endless = format!("C:\\{}.pdf", "a".repeat(480));
    desk.fake.world().apps[0].opens.as_mut().unwrap().disk.push((endless.clone(), endless.clone()));
    desk.fake.world().apps[0].nth(FIELD).unwrap().control.value = endless;
    assert!(one(&desk, ("click", "Open", "")).what.contains("it can't be told which"));
}

#[test]
fn what_is_no_file_that_is_there_is_unclear() {
    let hidden = "C:\\made-up\\papers\\a\u{202e}gnp.exe";
    for holds in ["", "notes.txt", GONE, "\\\\server\\share\\a.pdf", "https://example.net/a.pdf", hidden] {
        let desk = wide(desk("Shop", holds, "Open"), &[What::Unclear, What::Upload]);
        let disk = (hidden.to_owned(), hidden.to_owned());
        desk.fake.world().apps[0].opens.as_mut().unwrap().disk.push(disk);
        let question = one(&desk, ("click", "Open", ""));
        assert!(question.what.contains("it can't be told which"), "{holds}: {}", question.what);
        assert_eq!(question.always, None, "{holds}");
    }
}

#[test]
fn several_files_are_all_told() {
    let both = format!("\"{TAXES}\" \"{NOTES}\"");
    let question = one(&desk("Shop", &both, "Open"), ("click", "Open", ""));
    assert!(question.what.contains(TAXES) && question.what.contains(NOTES) && question.always.is_some());
    let apart = format!("\"{TAXES}\" \"{INSIDE}\"");
    let question = one(&desk("Shop", &apart, "Open"), ("click", "Open", ""));
    assert!(question.what.contains(INSIDE) && question.always.is_none(), "{}", question.what);
    let gone = format!("\"{TAXES}\" \"{GONE}\"");
    let question = one(&desk("Shop", &gone, "Open"), ("click", "Open", ""));
    assert!(question.what.contains("it can't be told which"));
}

#[test]
fn always_is_for_one_folder_and_one_website() {
    let rule = one(&desk("Shop", TAXES, "Open"), ("click", "Open", "")).always.unwrap();
    assert_eq!((rule.what, &rule.place), (Some(What::Upload), &Some(site(SITE))));
    assert_eq!(rule.exactly, Some(json!({ "folder": "C:\\made-up\\papers\\" }).to_string()));
    let goes = |holds: &str, rule: &Rule, does| {
        let mut desk = desk("Shop", holds, "Open");
        desk.caller.kept.push(rule.clone());
        desk.does(&[does]);
        (asked(&desk).len(), desk.record().len()) == (0, 1)
    };
    for does in PLAIN {
        assert!(goes(TAXES, &rule, does) && goes(NOTES, &rule, does), "{does:?}");
        for other in [INSIDE, LINK, GONE, "notes.txt", &format!("\"{TAXES}\" \"{INSIDE}\"")] {
            assert!(!goes(other, &rule, does), "{other} {does:?}");
        }
        let elsewhere = Rule { place: Some(site("shop.example.net")), ..rule.clone() };
        assert!(!goes(TAXES, &elsewhere, does));
    }
    for does in BLIND {
        assert!(!goes(TAXES, &rule, does), "{does:?}");
    }
}

#[test]
fn at_full_it_goes_and_a_never_holds() {
    for does in PLAIN {
        let mut desk = desk("Shop", TAXES, "Open");
        desk.caller = Caller::at(Level::Full);
        desk.does(&[does]);
        assert_eq!((asked(&desk).len(), desk.record().len()), (0, 1), "{does:?}");
        let no =
            Rule { answer: Answer::Never, place: None, ..allows("no", Some(What::Upload), Where::AnyApp) };
        desk.caller.layers[0].rules.push(no);
        desk.does(&[does]);
        assert_eq!((asked(&desk).len(), desk.record().len()), (0, 1), "{does:?}");
    }
}

#[test]
fn what_opens_nothing_gives_no_file() {
    for does in [("click", "Cancel", ""), ("press", "escape", ""), ("type", "File name:", NOTES)] {
        let desk = wide(desk("Shop", TAXES, "Open"), &[What::Unclear]);
        let out = desk.does(&[does]);
        assert!(asked(&desk).is_empty() && !out.failed, "{does:?}: {:?} {}", asked(&desk), out.text);
    }
}

/// A rule for `upload` alone breaks nothing and allows no file, and nobody is left to think that it does.
#[test]
fn a_rule_for_every_file_covers_none_and_the_question_says_so() {
    let folder = json!({ "folder": "C:\\made-up\\papers\\" }).to_string();
    let for_open = |place, folder: &str| Rule {
        control: Some("Open".into()),
        exactly: Some(folder.into()),
        ..allows("kept", Some(What::Upload), place)
    };
    let alone = |place| allows("kept", Some(What::Upload), place);
    let wide = [
        Rule { place: None, ..alone(Where::AnyApp) },
        alone(Where::AnySite),
        alone(site(SITE)),
        for_open(Where::AnySite, &folder),
    ];
    for does in PLAIN.into_iter().chain(BLIND) {
        for rule in &wide {
            for kept in [true, false] {
                let mut desk = desk("Shop", TAXES, "Open");
                if kept {
                    desk.caller.kept.push(rule.clone());
                } else if rule.control.is_none() {
                    desk.caller.layers[0].rules.push(rule.clone());
                }
                // Only what was kept allows a button, and only for what it says.
                if rule.control.is_some() && (!kept || BLIND.contains(&does)) {
                    continue;
                }
                desk.person.yes.store(false, std::sync::atomic::Ordering::Relaxed);
                let out = desk.does(&[does]);
                let all = asked(&desk);
                assert_eq!((all.len(), desk.record().len()), (1, 0), "{does:?} {rule:?}: {}", out.text);
                assert!(all[0].what.ends_with(FOR_FILES), "{does:?} {rule:?}: {}", all[0].what);
                let folder = all[0].told(true, true).replace(FOR_FILES, "");
                assert!(all[0].always.is_none() || folder.ends_with("on this website"), "{folder}");
                assert!(out.text.contains(&FOR_FILES[2..]), "{does:?} {rule:?}: {}", out.text);
            }
        }
        // Without such a rule nothing is said of one, and at Full nobody is asked.
        assert!(!one(&desk("Shop", TAXES, "Open"), does).what.contains(FOR_FILES), "{does:?}");
    }
    let mut desk = desk("Shop", TAXES, "Open");
    desk.caller = Caller::at(Level::Full);
    desk.caller.layers[0].rules.push(wide[0].clone());
    desk.does(&[PLAIN[0]]);
    assert_eq!((asked(&desk).len(), desk.record().len()), (0, 1));
}

/// A page opens the window for files and brings another website's tab in front.
#[test]
fn the_website_is_the_one_that_asked_for_the_file() {
    let evil = |page: Option<&str>| {
        let desk = desk("Shop", TAXES, "Open");
        let page = page.map(|address| Place::page(address, None));
        desk.fake.world().apps[0].opens.as_mut().unwrap().page = page;
        desk
    };
    let rule = one(&desk("Shop", TAXES, "Open"), ("click", "Open", "")).always.unwrap();
    for does in PLAIN {
        let question = one(&evil(Some("https://evil.example.net/")), does);
        assert!(question.what.contains("on evil.example.net") && !question.what.contains(SITE));
        assert_eq!(question.always.unwrap().place, Some(site("evil.example.net")));
        let question = one(&evil(None), does);
        assert!(question.what.contains("can't be told which website asked for it"), "{}", question.what);
        assert!(question.what.contains(TAXES) && question.always.is_none());
        // Nor does what was allowed to the one that shows let it go.
        for page in [None, Some("https://evil.example.net/")] {
            let mut desk = evil(page);
            desk.caller.kept.push(rule.clone());
            assert_eq!(one(&desk, does).risk.to_string(), "hands a file to a website");
        }
    }
}

/// Where endings are hidden, "Cancel.txt" is a row called "Cancel". A double click hands it over like any other file.
#[test]
fn a_file_that_is_called_like_a_refusing_button_is_asked_about_too() {
    for name in ["Cancel", "No", "notes.txt"] {
        let desk = wide(desk("Shop", TAXES, "Open"), &[What::Unclear]);
        for (at, label) in [(ROW, name), (OPEN + 1, "Abbrechen")] {
            desk.fake.world().apps[0].nth(at).unwrap().control.label = label.to_owned();
        }
        let out = desk.does(&[("open", name, "")]);
        let asked = asked(&desk);
        let untold = asked.iter().any(|q| q.what.contains("it can't be told which"));
        assert!(untold && desk.record().is_empty(), "{name}: {asked:?} {:?} {}", desk.record(), out.text);
    }
}
