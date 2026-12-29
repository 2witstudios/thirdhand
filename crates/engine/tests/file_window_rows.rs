//! The window for files where it takes no path, and the rows are clicked: what is asked, and what the agent is told to do next.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;

use common::{Desk, SITE, allows};
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where, Whose};
use hands::fake::{Does, Fake, Item, w};
use hands::{Chord, Control, Id, Place, Role, Site};
use serde_json::{Value, json};
use shop::{DIALOG, FIELD, OPEN, PLACE, ROW, TAXES, THEIRS, WAY, asked, choose, desk, rows};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Where the window takes no path the agent hears how it goes, and that way is asked about like every other.
#[test]
fn without_a_field_it_says_to_click_the_rows() {
    let mut desk = desk();
    // Who may use some websites alone sees no rows.
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.fake.world().apps[0].opens.as_mut().unwrap().bare = true;
    let out = choose(&desk, "Photo: No file chosen", TAXES);
    assert!(out.failed && out.text.contains("so the file is chosen by its rows"), "{}", out.text);
    assert!(desk.record().is_empty() && asked(&desk).is_empty());
    assert!(choose(&desk, "Open", TAXES).failed && desk.record().is_empty());
    desk.person.yes.store(true, Ordering::Relaxed);
    let out = desk.does(&[("click", "taxes 2026.pdf", ""), ("click", "Open", "")]);
    let all = asked(&desk);
    // The row is asked about too: any click in there can hand over a file, as far as the rules know.
    assert!(all.len() == 2 && all[1].contains(&format!("file “{TAXES}” on {SITE}")), "{all:?} {}", out.text);
    assert_eq!(desk.record(), [format!("opened {TAXES}")]);
}

/// What it says comes next is a step as it is sent, and whoever does as told gets there: one folder, the file, and it opens.
#[test]
fn each_answer_has_the_next_step_ready_and_the_last_one_opens_the_file() {
    let path = "/made-up/Downloads/taxes 2026.pdf";
    let desk = rows();
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.opens.as_mut().unwrap().disk.push((path.into(), path.into()));
    let row = app.nth(ROW).unwrap();
    (row.hidden, row.does) = (true, vec![Does::Say(FIELD, path.into())]);
    row.control.label += " · PDF · Today";
    app.nth(PLACE).unwrap().does = vec![Does::Show(ROW, true)];
    drop(world);
    let mut told = choose(&desk, "Open", path).text;
    for clicks in ["Downloads", "taxes 2026.pdf"] {
        assert!(desk.record().is_empty(), "{told}");
        let from = told.find("Next: ").unwrap() + 6;
        let mut steps = serde_json::Deserializer::from_str(&told[from..]).into_iter::<Value>();
        let step = steps.next().unwrap().unwrap();
        let after = &told[from + steps.byte_offset()..];
        let again = &after[after.find('{').unwrap()..];
        let again = serde_json::Deserializer::from_str(again).into_iter::<Value>().next().unwrap().unwrap();
        let line = format!("[{}] row \"{clicks}", step["target"].as_str().unwrap());
        assert!(told.contains(&line), "{line}: {told}");
        assert!(!desk.act("Browser", &json!([step])).failed);
        // It is chosen by now, though the fake doesn't mark it.
        told = desk.act("Browser", &json!([again])).text;
    }
    assert_eq!(desk.record(), [format!("opened {path}")], "{told}");
    // A whole path begins with a "/", and what comes before that is no name of a row.
    let desk = rows();
    desk.fake.world().apps[0].nth(PLACE).unwrap().control.label.clear();
    let told = choose(&desk, "Open", "/x/y").text;
    assert!(!told.contains("Next: ") && told.contains("ask the person to choose the file"), "{told}");
    // Nothing of the path shows, or all that does is chosen already.
    let desk = rows();
    for selected in [false, true] {
        desk.fake.world().apps[0].nth(PLACE).unwrap().control.selected = selected;
        let told = choose(&desk, "Open", if selected { "/x/Downloads/y" } else { "/x/y" }).text;
        assert!(!told.contains("Next: ") && told.contains("ask the person to choose the file"), "{told}");
    }
}

/// A file, a link to the folder that it is in, and that way to it. All of it goes with the last one.
#[cfg(unix)]
struct Linked(std::path::PathBuf);

#[cfg(unix)]
impl Linked {
    fn new(name: &str) -> (Linked, String, String) {
        let at = std::env::temp_dir().join(format!("thirdhand-{name}-{}", std::process::id()));
        std::fs::create_dir_all(at.join("real")).unwrap();
        let at = Linked(at.canonicalize().unwrap());
        std::fs::write(at.0.join("real/taxes 2026.pdf"), "x").unwrap();
        std::os::unix::fs::symlink(at.0.join("real"), at.0.join("way")).unwrap();
        let path = |of: &str| at.0.join(of).join("taxes 2026.pdf").to_str().unwrap().to_owned();
        let (real, way) = (path("real"), path("way"));
        (at, real, way)
    }
}

#[cfg(unix)]
impl Drop for Linked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The window tells where a file really is, and an agent may know it by a link.
#[cfg(unix)]
#[test]
fn a_path_through_a_link_is_the_same_file() {
    let (_at, real, way) = Linked::new("link");
    let desk = rows();
    desk.fake.world().apps[0].opens.as_mut().unwrap().disk.push((real.clone(), real.clone()));
    desk.fake.world().apps[0].nth(ROW).unwrap().does = vec![Does::Say(FIELD, real.clone())];
    assert!(!desk.does(&[("click", "taxes 2026.pdf", "")]).failed);
    let out = choose(&desk, "Open", &way);
    assert_eq!(desk.record(), [format!("opened {real}")], "{}", out.text);
}

/// Where a path of its own leads is nothing that an agent hears, nor whether anything is there.
#[cfg(unix)]
#[test]
fn an_agent_does_not_hear_where_its_path_leads() {
    let (_at, real, way) = Linked::new("untold");
    for one_site in [false, true] {
        for chosen in [None, Some("/made-up/other.txt")] {
            let mut desk = rows();
            if one_site {
                desk.caller = Caller { kept: Vec::new(), ..Caller::default() };
                desk.caller.kept.push(allows("site", None, Where::Site(hands::Site::Host(SITE.into()))));
            }
            let mut world = desk.fake.world();
            // The disk of the fake knows no other, so none is chosen then.
            world.apps[0].opens.as_mut().unwrap().disk =
                chosen.iter().map(|path| (THEIRS.to_owned(), (*path).to_owned())).collect();
            drop(world);
            let text = choose(&desk, "Open", &way).text;
            assert!(text.contains(&way), "{one_site} {chosen:?}: {text}");
            assert!(!text.contains(&real), "{one_site} {chosen:?}: {text}");
            assert!(desk.record().is_empty(), "{one_site} {chosen:?}");
            // Who may be on one website has to ask for the app itself.
            assert_eq!(asked(&desk).len(), usize::from(one_site), "{one_site} {chosen:?}");
        }
    }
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

/// Their stop ends that yes like every other, though the window stays.
#[test]
fn after_a_stop_looking_is_asked_about_anew() {
    let desk = rows();
    for all in 1..3 {
        assert!(!desk.does(&[("click", "Downloads", "")]).failed);
        assert_eq!(asked(&desk).len(), all);
        desk.engine.stop(true);
        desk.engine.stop(false);
    }
}

/// Somebody who says yes, and while they think the window is still filling itself.
struct Fills(Arc<Fake>, Mutex<Vec<String>>, Option<&'static str>);

impl Ask for Fills {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut row = w(Role::Row, "one more.txt");
        row.control.depth = 1;
        let mut world = self.0.world();
        world.apps[0].widgets.push(row);
        if let Some(page) = self.2 {
            world.apps[0].opens.as_mut().unwrap().page = Some(Place::page(page, None));
        }
        self.1.lock().unwrap().push(question.what.clone());
        Said::Once
    }
}

/// What the question names is a file and a website. The page behind goes on loading while they read it, and so may the list.
#[test]
fn a_yes_to_a_file_holds_whatever_else_changes_meanwhile() {
    let gives = |page| {
        let desk = rows();
        assert!(!desk.does(&[("click", "taxes 2026.pdf", "")]).failed);
        let fills = Fills(desk.fake.clone(), Mutex::default(), page);
        let call = Call { caller: desk.caller.clone(), person: &fills, cancelled: &|| false };
        let out = desk.engine.act(&call, "Browser", &json!([{ "do": "click", "target": "Open" }]));
        let all = fills.1.into_inner().unwrap();
        assert!(all.len() == 1 && all[0].contains(TAXES), "{all:?}");
        (out.failed, desk.record())
    };
    assert_eq!(gives(None), (false, vec![format!("opened {TAXES}")]));
    // But for no other website.
    assert_eq!(gives(Some("https://shop.example.net/")), (true, vec![]));
}

#[test]
fn a_yes_to_looking_is_for_the_window_whatever_it_shows_by_now() {
    let looks = |page| {
        let desk = rows();
        let fills = Fills(desk.fake.clone(), Mutex::default(), page);
        let call = Call { caller: desk.caller.clone(), person: &fills, cancelled: &|| false };
        let out = desk.engine.act(&call, "Browser", &json!([{ "do": "click", "target": "Downloads" }]));
        assert!(!out.failed, "{}", out.text);
        fills.1.into_inner().unwrap()
    };
    assert_eq!(looks(None), [LOOKS]);
    // But for no other website.
    let all = looks(Some("https://shop.example.net/"));
    assert!(all.len() == 2 && all[1].ends_with("on shop.example.net"), "{all:?}");
}

/// What is done to the desk first.
type Change<'a> = &'a dyn Fn(&Desk);

/// Each of these is asked about as if nothing were known of the rows.
#[test]
fn whatever_may_hand_over_or_is_not_known_is_asked_as_before() {
    let page = |desk: &Desk| desk.fake.world().apps[0].opens.as_mut().unwrap().page = None;
    let unknown = |desk: &Desk| desk.fake.world().apps[0].opens.as_mut().unwrap().rows.clear();
    let none = |_: &Desk| {};
    // The platform names one that isn't like them.
    let named = |desk: &Desk, change: fn(&mut Control)| {
        let app = &mut desk.fake.world().apps[0];
        change(&mut app.nth(WAY).unwrap().control);
        app.opens.as_mut().unwrap().rows.push(WAY);
    };
    let in_page = |desk: &Desk| named(desk, |c| c.place = Place::page("https://shop.example.net/", None));
    let outside = |desk: &Desk| {
        named(desk, |_| {});
        let all = &mut desk.fake.world().apps[0].widgets;
        let mut other = w(Role::Dialog, "Another");
        other.control.id = Id(1_000);
        all.insert(all.len() - 1, other);
    };
    let cases: [(&str, Change<'_>, Value); 6] = [
        ("a row of the page", &in_page, json!({"do": "click", "target": "way"})),
        ("a row outside of it", &outside, json!({"do": "click", "target": "way"})),
        ("a link", &none, json!({"do": "click", "target": "way"})),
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

/// One who may do everything, one at Ask, and one that may not know of the window. Whatever could open a file there is refused
/// before anybody is asked, since nobody could be told which file goes, and the last one hears nothing of it.
#[test]
fn nothing_that_could_open_a_file_goes_where_the_window_takes_no_path() {
    let id = |n: u64| Some(Id(1000 + n));
    let far = Some(Id(9999));
    let mut wrong = Vec::new();
    for who in ["ask", "full", "site"] {
        for focus in [None, id(ROW), id(OPEN), id(DIALOG), far] {
            for (verb, target) in [
                ("press", "return"),
                ("press", "enter"),
                ("press", "shift+return"),
                ("press", "cmd+return"),
                ("press", "cmd+down"),
                ("press", "cmd+o"),
                ("press", "cmd+backspace"),
                ("press", "alt+down"),
                ("press", "ctrl+n"),
                ("press", "f5"),
                ("press", "/"),
                ("menu", "File > Open"),
                ("open", "taxes 2026.pdf"),
                // A folder, where the page wants one, and a link.
                ("open", "shop.example.org"),
                ("open", "way"),
            ] {
                let mut desk = rows();
                match who {
                    "full" => desk.caller = Caller::at(Level::Full),
                    "site" => {
                        let place = Where::Site(Site::Host(SITE.into()));
                        desk.caller.layers[0]
                            .rules
                            .push(Rule { answer: Answer::Never, ..allows("no", None, place) });
                    }
                    _ => {}
                }
                let mut world = desk.fake.world();
                let (path, keys) = (vec!["File".into(), "Open".into()], Chord::parse("cmd+o").ok());
                world.apps[0].items.push(Item {
                    path,
                    keys,
                    does: vec![Does::Record("opened".into())],
                    shy: false,
                });
                world.apps[0].focus = focus;
                drop(world);
                let out = desk.does(&[(verb, target, "")]);
                let told = out.text.contains("Click the button that opens");
                if !out.failed
                    || !desk.record().is_empty()
                    || !asked(&desk).is_empty()
                    || told != (who != "site")
                {
                    wrong.push(format!("{who} {focus:?} {verb} {target}: {:?} {}", asked(&desk), out.text));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong, the first: {}", wrong.len(), wrong[0]);
}

/// A menu there, or beside it, renames the person's files or puts them into the Trash, whoever opened it. Only the rows and the two
/// buttons are used, by whoever may do everything too.
#[test]
fn nothing_else_in_the_window_is_pressed() {
    for (role, name) in [
        (Role::MenuItem, "Rename"),
        (Role::MenuItem, "Move to Trash"),
        (Role::MenuItem, "Duplicate"),
        (Role::Button, "New Folder"),
        (Role::Checkbox, "Hide extension"),
        (Role::Popup, "Tags"),
        (Role::Link, "way there"),
    ] {
        for (who, inside) in [("ask", true), ("full", true), ("site", true), ("ask", false), ("full", false)]
        {
            if !inside && role != Role::MenuItem {
                continue;
            }
            let mut desk = rows();
            match who {
                "full" => desk.caller = Caller::at(Level::Full),
                "site" => {
                    let place = Where::Site(Site::Host(SITE.into()));
                    let no = Rule { answer: Answer::Never, ..allows("no", None, place) };
                    desk.caller.layers[0].rules.push(no);
                }
                _ => {}
            }
            let mut more = w(role, name).does(vec![Does::Record("changed".into())]);
            more.control.depth = u8::from(inside);
            desk.fake.world().apps[0].widgets.push(more);
            let out = desk.does(&[("click", name, "")]);
            let quiet = out.failed && desk.record().is_empty() && asked(&desk).is_empty();
            let told = out.text.contains("only its rows and the buttons");
            assert!(
                quiet && told == (who != "site"),
                "{who} {inside} {name}: {:?} {}",
                asked(&desk),
                out.text
            );
        }
    }
    let desk = rows();
    assert!(!desk.does(&[("click", "Cancel", "")]).failed, "that one closes it");
}

/// A space on a button presses it, and letters look for a name in a list.
#[test]
fn what_opens_no_file_goes_to_the_list_and_not_to_a_button() {
    let id = |n: u64| Some(Id(1000 + n));
    for (focus, key, goes) in [
        (id(ROW), "down", true),
        (id(ROW), "x", true),
        (id(ROW), "space", true),
        (id(OPEN), "tab", true),
        (id(OPEN), "shift+tab", true),
        (id(OPEN), "space", false),
        (id(OPEN), "x", false),
        (id(OPEN), "backspace", false),
    ] {
        let mut desk = rows();
        desk.caller = Caller::at(Level::Full);
        desk.fake.world().apps[0].focus = focus;
        let before = desk.fake.world().journal.len();
        let out = desk.does(&[("press", key, "")]);
        let sent =
            desk.fake.world().journal[before..].iter().any(|e| matches!(e.action, hands::Action::Keys(..)));
        assert_eq!(sent, goes, "{focus:?} {key}: {}", out.text);
    }
}
