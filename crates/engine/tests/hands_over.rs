//! What starts another app without being called that follows the rule for coming in front as well: a file opened where
//! files are kept, and a link whose address is for an app.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use engine::Outcome;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Id, Kind, Role};

const SHOP: &str = "https://example.com/";
const NEVER: &str = "the answer to “front” is never";
const COMES: &str = "An app can come in front of you by it";

fn desk(mut app: FakeApp, kind: Kind, front: Answer) -> Desk {
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = Caller::at(Level::Full);
    let rule = Rule {
        answer: front,
        what: Some(What::Front),
        place: None,
        ..common::allows("no", None, Where::AnyApp)
    };
    desk.caller.layers[0].rules.push(rule);
    desk
}

fn done(widget: Widget) -> Widget {
    widget.does(vec![Does::Record("done".into())])
}

/// Files, of which this one is chosen and has the cursor.
fn files(row: &str, front: Answer) -> Desk {
    let mut row = done(w(Role::Row, row));
    row.control.selected = true;
    let mut all = vec![w(Role::Window, "Documents"), row, done(w(Role::Row, "Letters"))];
    all.push(done(w(Role::Button, "Open")));
    let did = || vec![Does::Record("done".into())];
    let app = FakeApp::new(1, "Files", all)
        .item("File > Open", "cmd+o", did(), false)
        .item("File > Open With > Reader", "", did(), false)
        .item("View > Show Tab Bar", "", did(), false);
    let desk = desk(app, Kind::Files, front);
    desk.fake.world().apps[0].focus = Some(Id(1002));
    desk
}

fn page(address: Option<&str>, front: Answer) -> Desk {
    let link = done(w(Role::Link, "Contact").at(SHOP));
    let link = address.map_or(link.clone(), |to| link.leads(to));
    let all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(SHOP), link];
    desk(FakeApp::new(1, "Browser", all), Kind::Browser, front)
}

fn never(desk: &Desk, out: &Outcome) -> bool {
    assert_eq!(out.text.contains(NEVER), desk.record().is_empty(), "{}", out.text);
    out.text.contains(NEVER)
}

/// What opens the row that is chosen.
const OPENS: [(&str, &str); 5] = [
    ("open", "ROW"),
    ("press", "cmd+o"),
    ("click", "Open"),
    ("menu", "File > Open"),
    ("menu", "File > Open With > Reader"),
];

#[test]
fn a_file_opened_where_files_are_kept_starts_an_app() {
    for (verb, target) in OPENS {
        for name in ["plan.txt", "invoice.pdf", "Reader.app", "setup.exe"] {
            let step = (verb, if target == "ROW" { name } else { target }, "");
            let refused = files(name, Answer::Never);
            assert!(never(&refused, &refused.does(&[step])), "{step:?} {name}");
            let free = files(name, Answer::Allow);
            assert!(!never(&free, &free.does(&[step])), "{step:?} {name}");
            // One question, which says so.
            let asks = files(name, Answer::Ask);
            assert!(asks.does(&[step]).failed && asks.record().is_empty(), "{step:?} {name}");
            asks.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
            asks.does(&[step]);
            assert_eq!(asks.record().len(), 1, "{step:?} {name}");
            let asked = asks.person.asked.lock().unwrap();
            assert!(asked.len() == 2 && asked.iter().all(|q| q.what.contains(COMES)), "{asked:?}");
        }
    }
}

/// Or "never" would end all going about in folders.
#[test]
fn what_may_be_a_folder_stays_free() {
    for (verb, target) in OPENS {
        let step = (verb, if target == "ROW" { "Taxes 2026" } else { target }, "");
        let desk = files("Taxes 2026", Answer::Never);
        assert!(!never(&desk, &desk.does(&[step])), "{step:?}");
    }
    // Beside a file that is chosen: the other row, and what opens nothing.
    for step in [("open", "Letters", ""), ("click", "Letters", ""), ("menu", "View > Show Tab Bar", "")] {
        let desk = files("plan.txt", Answer::Never);
        assert!(!never(&desk, &desk.does(&[step])), "{step:?}");
    }
}

#[test]
fn a_link_for_an_app_starts_it() {
    for to in [
        "mailto:ana@example.com",
        "zoommtg://zoom.example/join?confno=1",
        "tel:+15550100",
        "MAILTO:ana@example.com",
    ] {
        for step in [("click", "Contact", ""), ("open", "Contact", ""), ("press", "return", "")] {
            let with = |front| {
                let desk = page(Some(to), front);
                desk.fake.world().apps[0].focus = Some(Id(1003));
                desk
            };
            // Return comes to a link only on a real page, so what it did isn't looked at.
            let tells = |front| with(front).does(&[step]).text.contains(NEVER);
            assert!(tells(Answer::Never) && !tells(Answer::Allow), "{to} {step:?}");
            let asks = with(Answer::Ask);
            asks.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
            asks.does(&[step]);
            let asked = asks.person.asked.lock().unwrap();
            assert!(asked.len() == 1 && asked[0].what.contains(COMES), "{to} {asked:?}");
            drop(asked);
            assert_eq!(asks.record().len(), usize::from(step.0 != "press"));
        }
    }
}

/// What stays in the browser, and what can't be told.
#[test]
fn any_other_link_is_what_it_was() {
    let others = [
        "https://example.com/contact",
        "https://example.net/",
        "javascript:open()",
        "about:blank",
        "data:text/html,x",
        "blob:https://example.com/1",
        "web-extension://abc/x.html",
        "file:///a/b.txt",
        "#part",
        "contact",
        "",
    ];
    for to in others.map(Some).into_iter().chain([None]) {
        let desk = page(to, Answer::Never);
        assert!(!never(&desk, &desk.does(&[("click", "Contact", "")])), "{to:?}");
    }
}

/// Apart from the front, one for an app is asked about like one without an address, and so is what stands beside it.
#[test]
fn a_link_for_an_app_is_judged_like_one_without_an_address() {
    let names = [
        "Contact",
        "Soups",
        "Refunds",
        "Delete",
        "Delete your account",
        "How to delete your account",
        "Payments and refunds",
        "Subscriptions",
        "invoice.pdf",
        "$12.50",
        "",
    ];
    for name in names {
        let asks = |to: Option<&str>, target: &str| {
            let link = done(w(Role::Link, name).at(SHOP));
            let link = to.map_or(link.clone(), |to| link.leads(to));
            let send = done(w(Role::Button, "Send").at(SHOP));
            let all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(SHOP), link, send];
            let mut desk = desk(FakeApp::new(1, "Browser", all), Kind::Browser, Answer::Allow);
            desk.caller = common::known(Caller::default());
            desk.does(&[("click", target, "")]);
            desk.person.asked.lock().unwrap().iter().map(|q| (q.what.clone(), q.risk)).collect::<Vec<_>>()
        };
        for target in ["e1", "Send"] {
            assert_eq!(asks(Some("mailto:ana@example.com"), target), asks(None, target), "{name:?} {target}");
        }
    }
}

/// More than one can be chosen, and all of them open.
#[test]
fn a_file_among_what_is_chosen_starts_an_app_too() {
    let opens = |folder: bool, file: bool, cursor: u64, step| {
        let mut all = vec![w(Role::Window, "Documents")];
        for (name, chosen) in [("Taxes", folder), ("plan.txt", file)] {
            let mut row = done(w(Role::Row, name));
            row.control.selected = chosen;
            all.push(row);
        }
        let desk = desk(FakeApp::new(1, "Files", all), Kind::Files, Answer::Never);
        desk.fake.world().apps[0].focus = Some(Id(1000 + cursor));
        never(&desk, &desk.does(&[step]))
    };
    let (folder, file) = (("open", "Taxes", ""), ("open", "plan.txt", ""));
    assert!(opens(true, true, 2, folder), "both are chosen");
    assert!(
        !opens(true, false, 2, folder) && !opens(false, true, 3, folder),
        "the other isn't, or this one isn't"
    );
    assert!(opens(false, false, 2, file), "it needn't be chosen");
    // The cursor is somewhere that isn't shown.
    let refused = |file| {
        let mut row = w(Role::Row, if file { "plan.txt" } else { "Taxes" });
        row.control.selected = true;
        let app = FakeApp::new(1, "Files", vec![w(Role::Window, "Documents"), row]);
        let desk = desk(app, Kind::Files, Answer::Never);
        desk.fake.world().apps[0].focus = Some(Id(1099));
        desk.does(&[("press", "cmd+o", "")]).text.contains(NEVER)
    };
    assert!(refused(true));
}

/// Elsewhere it can open right there.
#[test]
fn a_file_in_any_other_app_is_free() {
    for kind in [Kind::Ordinary, Kind::Messenger] {
        let all = vec![w(Role::Window, "Project"), done(w(Role::Row, "plan.txt"))];
        let desk = desk(FakeApp::new(1, "Editor", all), kind, Answer::Never);
        assert!(!never(&desk, &desk.does(&[("open", "plan.txt", "")])), "{kind:?}");
    }
}

/// Where the cursor is can be unknown, and Return opens what is chosen all the same.
#[test]
fn return_opens_what_is_chosen_wherever_the_cursor_is() {
    for (row, file) in [("plan.txt", true), ("Taxes", false)] {
        for focus in [Some(Id(1099)), None] {
            for key in ["return", "cmd+return"] {
                let desk = files(row, Answer::Never);
                desk.fake.world().apps[0].focus = focus;
                let out = desk.does(&[("press", key, "")]);
                assert_eq!(out.text.contains(NEVER), file, "{row} {focus:?} {key}: {}", out.text);
            }
        }
    }
}

/// What Return comes to in this field, which holds this. Whether it is refused as something that starts an app.
fn sent_from(kind: Kind, field: &str, holds: &str, step: (&str, &str, &str)) -> bool {
    let field = w(Role::Field, field).holds(holds);
    let mut all = vec![w(Role::Window, "Window"), field, done(w(Role::Button, "Go"))];
    if kind == Kind::Browser {
        all.push(w(Role::Page, "Shop").at(SHOP));
    }
    let desk = desk(FakeApp::new(1, "App", all), kind, Answer::Never);
    desk.fake.world().apps[0].focus = Some(Id(1002));
    desk.does(&[step]).text.contains(NEVER)
}

const GOES: [(&str, &str, &str); 3] =
    [("press", "return", ""), ("press", "alt+return", ""), ("click", "Go", "")];

#[test]
fn an_address_for_an_app_that_is_typed_starts_it() {
    let address = |holds, step| sent_from(Kind::Browser, "Address and search bar", holds, step);
    for step in GOES {
        for to in [
            "mailto:ana@example.com",
            " MAILTO:ana@example.com",
            "mail\tto:ana@example.com",
            "tel:911",
            "x-app://a",
        ] {
            assert!(address(to, step), "{to:?} {step:?}");
        }
        for to in [
            "https://example.com/",
            "example.com",
            "example.com:8080",
            "example.com:8080/a",
            "localhost:3000",
            "about:blank",
            "file:///a/b.txt",
            "red tulips",
            "",
        ] {
            assert!(!address(to, step), "{to:?} {step:?}");
        }
    }
}

#[test]
fn a_file_that_is_typed_where_files_are_kept_starts_an_app() {
    let typed = |field, holds, step| sent_from(Kind::Files, field, holds, step);
    for step in GOES {
        for to in ["D:\\Papers\\plan.txt", "/papers/plan.txt", "plan.txt", "mailto:ana@example.com"] {
            assert!(typed("Address bar", to, step), "{to:?} {step:?}");
        }
        for to in ["D:\\Papers\\Taxes", "D:\\", "Documents"] {
            assert!(!typed("Address bar", to, step), "{to:?} {step:?}");
        }
        // Its new name, and what is looked for.
        assert!(!typed("Name", "plan.txt", step) && !typed("Search Documents", "plan.txt", step), "{step:?}");
    }
    assert!(typed("Go to folder", "/papers/plan.txt", GOES[0]), "a path says what it is");
}

/// Every button beside such an address can go there, but not those that leave it or get it anew.
#[test]
fn what_leaves_an_address_for_an_app_stays_free() {
    for (name, goes) in [("Back", false), ("Reload", false), ("New Tab", false), ("Go", true), ("Zorp", true)]
    {
        let field = w(Role::Field, "Address and search bar").holds("x-app://settings");
        let all = vec![w(Role::Window, "Settings"), field, done(w(Role::Button, name))];
        let desk = desk(FakeApp::new(1, "App", all), Kind::Browser, Answer::Never);
        assert_eq!(never(&desk, &desk.does(&[("click", name, "")])), goes, "{name}");
    }
}
