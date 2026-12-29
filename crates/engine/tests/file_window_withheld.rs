//! What the platform doesn't have used isn't used, whoever may what, and nobody is asked: a field in the system's window for files
//! renames a file of the person's when it is written to.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::chord::{Chord, Stays};
use engine::rules::{Caller, Level, Rule, What, Where};
use hands::fake::{Does, Fake, FakeApp, w};
use hands::{Clipboard, Holds, Id, Kind, Place, Role, Site};
use serde_json::{Value, json};

const WHY: &str = "it is the name of a file, and that isn't changed from here";
const NAME: u64 = 5;
const TRASH: u64 = 7;

/// A page with the system's window for files in front of it, and the cursor in the name of a file.
fn desk(who: &str) -> Desk {
    let did = |what: &str| vec![Does::Record(what.to_owned())];
    let page = Place::page("https://shop.example.org/", None);
    let mut all = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop"),
        w(Role::Button, "Photo"),
        w(Role::Dialog, "Open"),
        w(Role::Field, "Name").holds("notes.txt"),
        w(Role::Button, "Cancel").does(did("cancelled")),
        w(Role::MenuItem, "Move to Trash").does(did("in the Trash")),
    ];
    for (widget, depth) in all.iter_mut().zip([0, 1, 1, 1, 2, 2, 2]) {
        widget.control.depth = depth;
    }
    for widget in &mut all[1..3] {
        widget.control.place = page.clone();
    }
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    app.withheld = vec![(NAME, WHY), (TRASH, WHY)];
    app.focus = Some(Id(1000 + NAME));
    let mut desk = Desk::new(vec![app]);
    desk.fake.world().clipboard = Some(Clipboard { holds: Holds::Files, count: 0 });
    desk.caller = match who {
        "full" => Caller::at(Level::Full),
        _ => {
            let place = Where::Site(Site::Host("shop.example.org".to_owned()));
            let place = if who == "one site" { place } else { Where::AnySite };
            let unclear = Rule { place: None, ..allows("unclear", Some(What::Unclear), Where::AnyApp) };
            desk.caller.kept.push(allows("sites", None, place));
            desk.caller.layers[0].rules.push(unclear);
            desk.caller.clone()
        }
    };
    desk
}

fn holds(desk: &Desk) -> String {
    let fake: &Fake = &desk.fake;
    fake.world().apps[0].nth(NAME).unwrap().control.value.clone()
}

fn steps() -> [Value; 7] {
    let name = "Name";
    [
        json!({"do": "type", "target": name, "text": "gone"}),
        json!({"do": "click", "target": name}),
        json!({"do": "open", "target": name}),
        json!({"do": "press", "target": "return"}),
        json!({"do": "press", "target": "x"}),
        json!({"do": "press", "target": "backspace"}),
        json!({"do": "click", "target": "Move to Trash"}),
    ]
}

/// A platform that withholds nothing has each step judged as if there were no such list. These answers are those
/// of the engine before it had one.
#[test]
fn where_nothing_is_withheld_nothing_changes() {
    let all = ["gone", "notes.txt", "notes.txt", "notes.txt", "notes.txtx", "notes.tx", "notes.txt"];
    let trash = "click “Move to Trash” on shop.example.org. With “Name”: “notes.txt”".to_owned();
    for who in ["full", "any site", "one site"] {
        for (n, (step, then)) in steps().into_iter().zip(all).enumerate() {
            let desk = desk(who);
            desk.fake.world().apps[0].withheld.clear();
            let out = desk.engine.act(&desk.call(), "Browser", &json!([step]));
            let asked = desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect::<Vec<_>>();
            // Who may be on one website doesn't see the window by its names, and only the keys go there.
            let unseen = who == "one site" && !(3..=5).contains(&n);
            let (last, full) = (n == 6, who == "full");
            let asks = if last && who == "any site" { vec![trash.clone()] } else { vec![] };
            let did = if last && full { vec!["in the Trash"] } else { vec![] };
            let failed = unseen || last && !full;
            let got = (out.failed, asked, desk.record(), holds(&desk));
            let holds = if unseen { "notes.txt" } else { then }.to_owned();
            assert_eq!(
                got,
                (failed, asks, did.into_iter().map(str::to_owned).collect(), holds),
                "{who} {step}"
            );
            let by_name = out.text.contains("No control has that label.");
            assert_eq!(by_name, unseen, "{who} {step}: {}", out.text);
            assert!(!out.text.contains("It can't be used now"), "{who} {step}: {}", out.text);
        }
    }
}

#[test]
fn what_is_withheld_is_not_used_by_anybody() {
    // With a file on the clipboard, which a page would be asked about.
    let paste = json!({"do": "press", "target": "cmd+v"});
    let steps = steps().into_iter().chain([paste]).collect::<Vec<_>>();
    let run = |who, step: &Value| {
        let desk = desk(who);
        let out = desk.engine.act(&desk.call(), "Browser", &json!([step]));
        let asked = desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect::<Vec<_>>();
        (out, asked, desk.record(), holds(&desk))
    };
    for who in ["full", "any site", "one site"] {
        for step in &steps {
            let (out, asked, record, holds) = run(who, step);
            let quiet = out.failed && asked.is_empty() && record.is_empty() && holds == "notes.txt";
            assert!(quiet, "{who} {step}: {asked:?} {record:?} {holds} {}", out.text);
            // Who may be on one website isn't told that such a window is open.
            assert_eq!(out.text.contains(WHY), who != "one site", "{who} {step}: {}", out.text);
        }
    }
    let (out, _, record, _) = run("full", &json!({"do": "click", "target": "Cancel"}));
    assert!(!out.failed && record == ["cancelled"], "what isn't withheld is used: {}", out.text);
    let (out, ..) = run("full", &json!({"do": "press", "target": "escape"}));
    assert!(!out.failed, "it can always be closed: {}", out.text);
}

/// Only these open nothing by themselves. Whoever adds a key has it left out until it is known.
#[test]
fn a_key_that_opens_nothing_is_known_and_all_others_are_not() {
    let all = |stays| {
        let keys = "tab shift+tab left right up down home end pageup pagedown escape space shift+space a Z shift+a 7 backspace delete \
            shift+left shift+backspace return shift+return f2 f5 . / cmd+a cmd+o cmd+down cmd+backspace ctrl+a alt+x alt+down";
        let is = |key: &&str| Chord::parse(key).unwrap().stays() == stays;
        keys.split_whitespace().filter(is).collect::<Vec<_>>().join(" ")
    };
    let moves = "tab shift+tab left right up down home end pageup pagedown escape";
    assert_eq!(all(Some(Stays::Moves)), moves);
    assert_eq!(all(Some(Stays::Types)), "space a Z shift+a 7");
    assert_eq!(all(Some(Stays::Takes)), "backspace delete");
}
