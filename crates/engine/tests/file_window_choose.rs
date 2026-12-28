//! A file for a website in one step: `choose` on the page's button, with the path. The person sees the same question as for
//! any other way, and nothing goes but the file that was asked for.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, SITE, allows};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where, Whose};
use engine::{Call, Outcome, receipt::Receipt};
use hands::fake::{Does, Fake, FakeApp, Opens, Twist, Widget, w};
use hands::{Action, Kind, Place, Role, Site};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

const TAXES: &str = "C:\\made-up\\papers\\taxes 2026.pdf";
const NOTES: &str = "/made-up/papers/notes.txt";
const THEIRS: &str = "C:\\made-up\\papers\\diary.txt";
const BUTTON: u64 = 3;
const DIALOG: u64 = 4;
const FIELD: u64 = 5;
const ROW: u64 = 6;
const OPEN: u64 = 7;

/// A page whose button brings up the window for files.
fn desk() -> Desk {
    with(Vec::new())
}

/// The same with more in the window for files.
fn with(more: Vec<Widget>) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let page = |widget| {
        let mut widget = deep(widget, 1);
        widget.control.place = Place::page(&format!("https://{SITE}/"), None);
        widget
    };
    let last = OPEN + 1 + more.len() as u64;
    let all = |on| (DIALOG..=last).map(move |n| Does::Show(n, on));
    let shut: Vec<Does> =
        [Does::Record(format!("opened {{{FIELD}}}"))].into_iter().chain(all(false)).collect();
    let later = |does: Does| Does::Later(300, Box::new(does));
    let mut widgets = vec![
        deep(w(Role::Window, "Shop"), 0),
        page(w(Role::Page, "Shop")),
        page(w(Role::Button, "Photo: No file chosen").does(all(true).map(later).collect())),
        // A window of its own, as both systems have it.
        deep(w(Role::Dialog, "Open"), 0),
        deep(w(Role::Combo, "File name:"), 1).holds(THEIRS),
        deep(w(Role::Row, "taxes 2026.pdf"), 2).does(vec![Does::Say(FIELD, TAXES.into())]),
        deep(w(Role::Button, "Open"), 1).does(shut),
        deep(w(Role::Button, "Cancel"), 1).does(all(false).collect()),
    ];
    widgets.extend(more);
    for widget in &mut widgets[3..] {
        widget.hidden = true;
    }
    let mut app = FakeApp::new(1, "Browser", widgets);
    app.app.kind = Kind::Browser;
    let disk = [TAXES, NOTES, THEIRS].map(|path| (path.to_owned(), path.to_owned())).to_vec();
    let page = Some(Place::page(&format!("https://{SITE}/"), None));
    app.opens = Some(Opens { by: (FIELD, OPEN), disk, page, ..Opens::default() });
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
    for path in ["C:\\made-up\\papers\\gone.pdf", "C:\\made-up\\papers"] {
        let mut desk = desk();
        desk.caller.kept.push(folder());
        let out = choose(&desk, "Photo: No file chosen", path);
        assert!(out.failed && out.text.contains("so nothing was opened"), "{}", out.text);
        assert!(desk.record().is_empty() && asked(&desk).is_empty(), "{path}: {:?}", asked(&desk));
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
        desk.fake.world().apps[0].nth(BUTTON).unwrap().does.push(Does::Nap(naps));
        let out = choose(&desk, "Photo: No file chosen", TAXES);
        assert_eq!(desk.record() == [format!("opened {TAXES}")], comes, "{naps}: {}", out.text);
        if !comes {
            assert!(matches!(out.receipts[..], [Receipt::Sent(_)]), "{}", out.text);
            assert!(out.text.contains("It was pressed, and the app doesn't answer since"), "{}", out.text);
        }
    }
}

/// A browser can drop a press right after its last window has gone (run 52343342295). Nothing that follows is done then.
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

/// Where the window takes no path the agent hears how it goes, and that way is asked about like every other.
#[test]
fn without_a_field_it_says_to_click_the_rows() {
    let mut desk = desk();
    // Who may use some websites alone sees no rows.
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.fake.world().apps[0].opens.as_mut().unwrap().bare = true;
    let out = choose(&desk, "Photo: No file chosen", TAXES);
    assert!(out.failed && out.text.contains("Click the folders and the file in its rows"), "{}", out.text);
    assert!(desk.record().is_empty() && asked(&desk).is_empty());
    assert!(choose(&desk, "Open", TAXES).failed && desk.record().is_empty());
    desk.person.yes.store(true, Ordering::Relaxed);
    let out = desk.does(&[("click", "taxes 2026.pdf", ""), ("click", "Open", "")]);
    let all = asked(&desk);
    // The row is asked about too: any click in there can hand over a file, as far as the rules know.
    assert!(all.len() == 2 && all[1].contains(&format!("file “{TAXES}” on {SITE}")), "{all:?} {}", out.text);
    assert_eq!(desk.record(), [format!("opened {TAXES}")]);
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
    let mut desk = desk();
    desk.fake.world().apps[0].app.kind = Kind::Ordinary;
    desk.caller.kept.clear();
    assert!(choose(&desk, "Photo: No file chosen", TAXES).failed && desk.record().is_empty());
}

const PLACE: u64 = 9;
const DEEP: u64 = 10;

/// The window without a field: its places, a plain folder called like a website, and what may be neither.
fn rows() -> Desk {
    let row = |label: &str| {
        let mut row = w(Role::Row, label).does(vec![Does::Record(format!("shows {label}"))]);
        row.control.depth = 1;
        row
    };
    let mut desk = with(["Downloads", "shop.example.org", "way"].map(row).to_vec());
    let mut opens = desk.fake.world().apps[0].opens.clone().unwrap();
    (opens.bare, opens.rows, opens.folders) = (true, vec![ROW], vec![PLACE, DEEP]);
    desk.fake.world().apps[0].opens = Some(opens);
    desk.caller.agent = Some(Whose::Agent("studio".into(), "one".into()));
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.person.yes.store(true, Ordering::Relaxed);
    let out = desk.does(&[("click", "Photo: No file chosen", ""), ("wait", "Downloads", "")]);
    assert!(!out.failed, "{}", out.text);
    desk.person.asked.lock().unwrap().clear();
    desk
}

const LOOKS: &str = "look through your files to find one for the page on example.com";

#[test]
fn a_file_three_folders_deep_takes_two_questions_and_one_on_the_screen_takes_one() {
    let desk = rows();
    for folder in ["Downloads", "shop.example.org", "shop.example.org"] {
        assert!(!desk.does(&[("click", folder, "")]).failed, "{folder}");
    }
    let last = [("click", "taxes 2026.pdf", ""), ("click", "Open", "")];
    assert!(!desk.does(&last).failed);
    let all = asked(&desk);
    assert!(all.len() == 2 && all[0] == LOOKS && all[1].contains(&format!("“{TAXES}” on {SITE}")), "{all:?}");
    let desk = rows();
    assert!(!desk.does(&last).failed);
    let all = asked(&desk);
    assert!(all.len() == 1 && all[0].contains(TAXES), "{all:?}");
}

#[test]
fn a_no_to_looking_says_what_works_and_another_agent_is_asked_anew() {
    let mut desk = rows();
    desk.person.yes.store(false, Ordering::Relaxed);
    let out = desk.does(&[("click", "Downloads", "")]);
    assert!(
        out.failed && out.text.contains("Ask them to choose the file in that window themselves"),
        "{}",
        out.text
    );
    assert!(desk.record().is_empty());
    // They see that one themselves, and it is only selected.
    assert!(!desk.does(&[("click", "taxes 2026.pdf", "")]).failed);
    desk.person.yes.store(true, Ordering::Relaxed);
    for (agent, more) in [("one", 1), ("one", 0), ("two", 1), ("one", 0)] {
        desk.person.asked.lock().unwrap().clear();
        desk.caller.agent = Some(Whose::Agent("studio".into(), agent.into()));
        assert!(!desk.does(&[("click", "Downloads", "")]).failed);
        assert_eq!(asked(&desk).len(), more, "{agent}");
    }
}

/// Somebody who says yes, and while they think the window is still filling itself.
struct Fills(Arc<Fake>, Mutex<Vec<String>>);

impl Ask for Fills {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut row = w(Role::Row, "one more.txt");
        row.control.depth = 1;
        self.0.world().apps[0].widgets.push(row);
        self.1.lock().unwrap().push(question.what.clone());
        Said::Once
    }
}

#[test]
fn a_yes_to_looking_is_for_the_window_whatever_it_shows_by_now() {
    let desk = rows();
    let fills = Fills(desk.fake.clone(), Mutex::default());
    let call = Call { caller: desk.caller.clone(), person: &fills, cancelled: &|| false };
    let out = desk.engine.act(&call, "Browser", &json!([{ "do": "click", "target": "Downloads" }]));
    let all = fills.1.lock().unwrap();
    assert!(!out.failed && all[..] == [LOOKS], "{all:?}, {}", out.text);
}

/// What is done to the desk first.
type Change<'a> = &'a dyn Fn(&Desk);

/// Each of these is asked about as if nothing were known of the rows.
#[test]
fn whatever_may_hand_over_or_is_not_known_is_asked_as_before() {
    let page = |desk: &Desk| desk.fake.world().apps[0].opens.as_mut().unwrap().page = None;
    let unknown = |desk: &Desk| desk.fake.world().apps[0].opens.as_mut().unwrap().rows.clear();
    let none = |_: &Desk| {};
    let cases: [(&str, Change<'_>, Value); 7] = [
        ("a double click on a file", &none, json!({"do": "open", "target": "taxes 2026.pdf"})),
        // Where folders are chosen it gives the page one.
        ("a double click on a folder", &none, json!({"do": "open", "target": "shop.example.org"})),
        ("a link", &none, json!({"do": "click", "target": "way"})),
        ("a link that is opened", &none, json!({"do": "open", "target": "way"})),
        (
            "the agent calls it risky",
            &none,
            json!({"do": "click", "target": "taxes 2026.pdf", "risky": true}),
        ),
        ("the person opened it", &page, json!({"do": "click", "target": "taxes 2026.pdf"})),
        ("a press can open it", &unknown, json!({"do": "click", "target": "taxes 2026.pdf"})),
    ];
    for (name, change, step) in cases {
        let desk = rows();
        change(&desk);
        desk.act("Browser", &json!([step]));
        let all = asked(&desk);
        assert!(all.len() == 1 && !all[0].contains("look through"), "{name}: {all:?}");
    }
    let mut desk = rows();
    let no = Rule { answer: Answer::Never, ..allows("no", Some(What::Upload), Where::AnySite) };
    desk.caller.layers[0].rules.push(no);
    for row in ["taxes 2026.pdf", "Downloads"] {
        assert!(desk.does(&[("click", row, "")]).failed && asked(&desk).is_empty(), "{row}");
    }
}
