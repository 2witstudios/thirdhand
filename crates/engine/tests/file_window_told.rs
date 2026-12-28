//! What an agent that may use only some websites is told of the window in which one of them asks for a file: the field for
//! its name, and the buttons that open and refuse. The person's files, folders and words stay theirs.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, SITE, allows};
use engine::guard::{Guard, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where, Whose};
use engine::table::Table;
use hands::fake::{Does, FakeApp, Opens, Widget, w};
use hands::{Action, Hands, Id, Kind, Moment, Place, Role, Scope, Site};

const PATH: &str = "C:\\made-up\\papers\\taxes 2026.pdf";
const THEIRS: &str = "C:\\made-up\\private\\diary.txt";
const FIELD: u64 = 4;
const OPEN: u64 = 14;

/// The page, and the window for files with all that a system shows in it.
fn desk() -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let mut page = deep(w(Role::Page, "Shop"), 1);
    page.control.place = Place::page(&format!("https://{SITE}/"), None);
    let mut app = FakeApp::new(
        1,
        "Browser",
        vec![
            deep(w(Role::Window, "Shop"), 0),
            page,
            deep(w(Role::Dialog, "Choose for secret-project"), 1),
            deep(w(Role::Combo, "File name:").holds(THEIRS), 2),
            // The suggestions below the field.
            deep(w(Role::Option, "C:\\made-up\\suggested.txt"), 3),
            // The line with the folder, also when it is called like something of the browser's own.
            deep(w(Role::Group, "Address: private-folder"), 2),
            deep(w(Role::Button, "crumb-folder"), 3),
            deep(w(Role::Button, "No"), 3),
            deep(w(Role::Field, "Address and search bar").holds("typed-folder"), 3),
            // The list, and what is beside it.
            deep(w(Role::Row, "diary.txt").holds("12 KB"), 3),
            deep(w(Role::Text, "last-week"), 3),
            deep(w(Role::Button, "Reload"), 2),
            deep(w(Role::Popup, "kind-of-files").holds("custom-kind"), 2),
            deep(w(Role::Button, "Open"), 2),
            deep(w(Role::Button, "Cancel"), 2),
        ],
    );
    app.app.kind = Kind::Browser;
    let disk = [PATH, THEIRS].map(|path| (path.to_owned(), path.to_owned())).to_vec();
    let page = Some(Place::page(&format!("https://{SITE}/"), None));
    app.opens = Some(Opens { by: (FIELD, OPEN), disk, page, ..Opens::default() });
    app.focus = Some(Id(1000 + FIELD));
    let mut desk = Desk::new(vec![app]);
    desk.caller.agent = agent("one");
    desk
}

fn agent(name: &str) -> Option<Whose> {
    Some(Whose::Agent("studio".into(), name.into()))
}

/// What no agent of this kind is told, whatever it does.
const PRIVATE: [&str; 16] = [
    "secret-project",
    "suggested",
    "private",
    "crumb",
    "\"No\"",
    "Address",
    "typed-folder",
    "diary",
    "12 KB",
    "last-week",
    "Reload",
    "kind-of-files",
    "custom-kind",
    "] row",
    "] option",
    " group",
];

fn tells_nothing(text: &str) {
    for private in PRIVATE {
        assert!(!text.contains(private), "{private}: {text}");
    }
}

fn typed(desk: &Desk) {
    let out = desk.does(&[("type", "File name:", PATH)]);
    assert!(!out.failed, "{}", out.text);
    tells_nothing(&out.text);
}

#[test]
fn it_is_told_the_field_and_the_two_buttons_and_nothing_else() {
    let desk = desk();
    let text = desk.look("Browser");
    tells_nothing(&text);
    for told in ["combobox \"File name:\"", "button \"Open\"", "button \"Cancel\""] {
        assert!(text.contains(told), "{told}: {text}");
    }
    // Nor by what it looks for, or by what a step that finds nothing says.
    for private in ["diary", "suggested", "crumb-folder", "typed-folder", "No"] {
        let out = desk.does(&[("click", private, "")]);
        assert!(out.failed && !out.text.contains("made-up"), "{private}: {}", out.text);
        let sought = desk.engine.look(&desk.call(), Some("Browser"), None, Some(private));
        assert!(!sought.text.contains("made-up") && !sought.text.contains("12 KB"), "{}", sought.text);
    }
    assert!(desk.record().is_empty());
}

#[test]
fn whoever_may_read_every_website_is_told_all_of_it() {
    let mut desk = desk();
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    let text = desk.look("Browser");
    assert!(text.contains("diary.txt") && text.contains("suggested") && text.contains(THEIRS), "{text}");
}

#[test]
fn what_stands_in_the_field_is_told_to_the_one_that_typed_it_alone() {
    let mut desk = desk();
    typed(&desk);
    assert!(desk.look("Browser").contains(PATH), "{}", desk.look("Browser"));
    // Another agent's words are none of this one's, and neither are those of one that nobody vouches for.
    for other in [agent("two"), Some(Whose::Connection(1)), None] {
        desk.caller.agent = other;
        let text = desk.look("Browser");
        assert!(text.contains("File name:") && !text.contains("taxes"), "{text}");
    }
    desk.caller.agent = agent("one");
    // The person writes something else, or goes on from there.
    for theirs in [THEIRS.to_owned(), format!("{PATH} private"), PATH[..PATH.len() - 1].to_owned()] {
        desk.fake.world().apps[0].nth(FIELD).unwrap().control.value.clone_from(&theirs);
        let text = desk.look("Browser");
        assert!(text.contains("File name:") && !text.contains("made-up"), "{theirs}: {text}");
    }
}

const WHY: &str = "Ask the person to give the folder.";

/// The window's files are icons, one of them called like a button of the browser's, and its button is off for a folder.
fn withholds(desk: &Desk, told: bool) {
    let app = &mut desk.fake.world().apps[0];
    app.nth(OPEN).unwrap().control.disabled = true;
    app.opens.as_mut().unwrap().withheld = if told { vec![(OPEN, WHY), (12, WHY)] } else { Vec::new() };
}

/// Until it may be on a website it hears nothing of it, not even why something can't be done there.
#[test]
fn why_something_is_withheld_is_told_only_to_whom_may_be_there() {
    let evil = || Some(Place::page("https://evil.example.net/", None));
    for (page, never) in
        [(None, false), (None, true), (evil(), false), (evil(), true), (Some(on_site()), false)]
    {
        for target in ["Reload", "Open"] {
            let [before, now] = [false, true].map(|told| {
                let mut desk = desk();
                if never {
                    only(&mut desk);
                }
                desk.person.yes.store(false, std::sync::atomic::Ordering::Relaxed);
                desk.fake.world().apps[0].opens.as_mut().unwrap().page.clone_from(&page);
                withholds(&desk, told);
                let out = desk.does(&[("click", target, "")]);
                let asked: Vec<_> =
                    desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect();
                assert!(desk.record().is_empty(), "{:?}", desk.record());
                (out.text, asked)
            });
            assert_eq!(before, now, "{page:?} {never} {target}");
            assert!(!now.0.contains(WHY), "{}", now.0);
        }
    }
    // Who may read all of it hears it, and nobody is asked. A rule that says never is said first.
    for never in [false, true] {
        for target in ["Reload", "Open"] {
            let mut desk = desk();
            desk.caller.kept.push(allows("sites", None, Where::AnySite));
            let no = Rule { answer: Answer::Never, ..allows("no", Some(What::Upload), Where::AnySite) };
            desk.caller.layers[0].rules.extend(never.then_some(no));
            withholds(&desk, true);
            let out = desk.does(&[("click", target, "")]);
            assert_eq!(out.text.contains(WHY), !never, "{target}: {}", out.text);
            assert!(out.failed && desk.person.asked.lock().unwrap().is_empty(), "{target}: {}", out.text);
        }
    }
}

/// Another page can open the window, bring this one in front or be unknown.
#[test]
fn for_a_page_it_may_not_use_or_nobody_knows_it_is_told_nothing_of_it() {
    let framed =
        Place::page("https://evil.example.net/", Some(&Place::page(&format!("https://{SITE}/"), None)));
    for page in [None, Some(Place::page("https://evil.example.net/", None)), Some(framed)] {
        let desk = desk();
        desk.fake.world().apps[0].opens.as_mut().unwrap().page = page.clone();
        let text = desk.look("Browser");
        for private in ["project", "suggested", "crumb", "diary", "12 KB", "last-week", "kind"] {
            assert!(!text.contains(private), "{page:?} {private}: {text}");
        }
        assert!(!text.contains("File name:") && !text.contains(THEIRS), "{page:?}: {text}");
    }
}

/// The page that asked may be used, and the one that shows now may not.
#[test]
fn over_a_page_it_may_not_use_it_is_told_nothing_of_it() {
    let desk = desk();
    desk.fake.world().apps[0].nth(2).unwrap().control.place = Place::page("https://bank.example.net/", None);
    let text = desk.engine.look(&desk.call(), Some("Browser"), None, None).text;
    assert!(!text.contains("File name:") && !text.contains("diary") && !text.contains("made-up"), "{text}");
}

#[test]
fn it_can_give_its_file_and_learns_nothing_of_another() {
    let desk = desk();
    typed(&desk);
    desk.does(&[("click", "Open", "")]);
    let what = desk.person.asked.lock().unwrap()[0].what.clone();
    assert!(what.contains(PATH) && what.contains(SITE), "{what}");
    // The person's own file in the field: they are asked by its path, and the agent doesn't hear it.
    let desk = self::desk();
    desk.person.yes.store(false, std::sync::atomic::Ordering::Relaxed);
    let out = desk.does(&[("click", "Open", "")]);
    assert!(desk.person.asked.lock().unwrap()[0].what.contains(THEIRS));
    tells_nothing(&out.text);
    let rule = allows("wide", Some(What::Upload), Where::Site(Site::Host(SITE.into())));
    let mut desk = self::desk();
    desk.person.yes.store(false, std::sync::atomic::Ordering::Relaxed);
    desk.caller = Caller { kept: [desk.caller.kept.clone(), vec![rule]].concat(), ..desk.caller };
    let out = desk.does(&[("click", "Open", "")]);
    tells_nothing(&out.text);
    assert!(out.text.contains("more than you may see. The `upload` rule covers no file"), "{}", out.text);
}

/// On a real system the window for files is a window of its own, with no page in it.
#[test]
fn one_websites_agent_is_asked_about_the_file_alone() {
    let desk = desk();
    for widget in desk.fake.world().apps[0].widgets.iter_mut().skip(2) {
        widget.control.depth -= 1;
    }
    let out = desk.does(&[("type", "File name:", PATH), ("click", "Open", "")]);
    let asked: Vec<_> = desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect();
    assert!(asked.len() == 1 && asked[0].contains(&format!("“{PATH}” on {SITE}")), "{asked:?} {}", out.text);
}

fn on_site() -> Place {
    Place::page(&format!("https://{SITE}/"), None)
}

/// At Full, and on this website alone.
fn only(desk: &mut Desk) {
    let never = Rule { answer: Answer::Never, ..allows("others", None, Where::AnySite) };
    desk.caller = Caller { agent: agent("one"), ..Caller::at(Level::Full) };
    desk.caller.layers[0].rules = vec![never, allows("these", None, Where::Site(Site::Host(SITE.into())))];
}

/// With the keyboard one gets to what one isn't told of, and there a key deletes a file of the person's.
#[test]
fn a_key_among_the_persons_files_is_on_no_website() {
    // With the window for files in the page's window, and as one of its own.
    for own in [false, true] {
        for (at, key, goes) in [("diary.txt", "delete", false), ("File name:", "delete", true)] {
            let mut desk = desk();
            only(&mut desk);
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            app.widgets.iter_mut().skip(2).filter(|_| own).for_each(|w| w.control.depth -= 1);
            app.focus = app.widgets.iter().find(|w| w.control.label == at).map(|w| w.control.id);
            world.front = Some(1);
            drop(world);
            let out = desk.does(&[("press", key, "")]);
            assert_eq!(!out.text.contains("REFUSED"), goes, "{own} {at}: {}", out.text);
        }
    }
    // It isn't told of the row, so this is how the guard sees it.
    let mut desk = desk();
    only(&mut desk);
    let app = desk.fake.world().apps[0].app.clone();
    let view = desk.fake.read(&app, Scope::Whole, Moment(std::time::Duration::from_secs(60))).unwrap();
    let row = view.controls.iter().find(|c| c.label == "diary.txt").unwrap().clone();
    let table = Table::new(desk.caller.clone(), Vec::new());
    for action in [Action::Open(row.clone()), Action::Press(row)] {
        let verdict = Guard::default().judge(&table, common::case(app.clone(), action.clone(), &view), None);
        assert!(matches!(verdict, Verdict::Never(_)), "{action:?}: {verdict:?}");
    }
}

/// The page that asked counts, and never the one that happens to show: in neither direction.
#[test]
fn a_step_there_is_on_the_page_that_asked_and_not_on_the_one_in_front() {
    let evil = || Place::page("https://evil.example.net/", None);
    for own in [false, true] {
        for (asks, goes) in [(Some(evil()), false), (None, false), (Some(on_site()), true)] {
            let mut desk = desk();
            only(&mut desk);
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            app.widgets.iter_mut().skip(2).filter(|_| own).for_each(|w| w.control.depth -= 1);
            app.opens.as_mut().unwrap().page.clone_from(&asks);
            world.front = Some(1);
            drop(world);
            let out = desk.does(&[("press", "delete", "")]);
            assert_eq!(!out.text.contains("REFUSED"), goes, "{own} {asks:?}: {}", out.text);
        }
    }
}

/// A page's window with a window for files in it, and nobody says where the cursor is: a key may go to the list.
#[test]
fn a_key_that_nobody_knows_the_place_of_is_on_no_website() {
    for own in [false, true] {
        let mut desk = desk();
        only(&mut desk);
        let mut world = desk.fake.world();
        let app = &mut world.apps[0];
        app.widgets.iter_mut().skip(2).filter(|_| own).for_each(|w| w.control.depth -= 1);
        app.focus = None;
        world.front = Some(1);
        drop(world);
        let out = desk.does(&[("press", "ctrl+d", "")]);
        assert!(out.text.contains("REFUSED") && desk.record().is_empty(), "{own}: {}", out.text);
    }
}

/// A window for files that is another website's, or nobody's that is known: `choose` doesn't say that it is there.
#[test]
fn choose_does_not_tell_of_another_websites_window() {
    for page in [None, Some(Place::page("https://evil.example.net/", None))] {
        for (target, never) in [("Photo", false), ("Photo", true), ("Open", false), ("Open", true)] {
            for bare in [false, true] {
                let mut desk = desk();
                if never {
                    only(&mut desk);
                }
                let mut world = desk.fake.world();
                let mut photo = w(Role::Button, "Photo");
                (photo.control.depth, photo.control.place) = (2, on_site());
                world.apps[0].widgets.push(photo);
                let opens = world.apps[0].opens.as_mut().unwrap();
                (opens.page, opens.bare) = (page.clone(), bare);
                drop(world);
                let out = desk.does(&[("choose", target, PATH)]);
                let said = out.text.split("Window now").next().unwrap().to_lowercase();
                assert!(
                    out.failed && !said.contains("window for files"),
                    "{page:?} {target} {never}: {}",
                    out.text
                );
            }
        }
    }
}

/// After its own press one can come that is the person's, another website's or its own, and nobody knows which. To an agent
/// that may not hear of it all of them are the same, and it isn't told that none came.
#[test]
fn choose_does_not_tell_that_a_window_came_which_it_may_not_hear_of() {
    let choose = |page: &Option<Place>, all: bool, comes: bool| {
        let mut desk = desk();
        if all {
            desk.caller.kept.push(allows("sites", None, Where::AnySite));
        }
        desk.caller.kept.push(allows("unclear", Some(What::Unclear), Where::Site(Site::Host(SITE.into()))));
        let mut world = desk.fake.world();
        let app = &mut world.apps[0];
        let last = app.widgets.len() as u64;
        app.widgets[2..].iter_mut().for_each(|w| w.hidden = true);
        let shows = (3..=last).filter(|_| comes).map(|n| Does::Later(300, Box::new(Does::Show(n, true))));
        let mut photo = w(Role::Button, "Photo").does(shows.collect());
        (photo.control.depth, photo.control.place) = (2, on_site());
        // Beside the page, after what the window has.
        app.widgets.push(photo);
        app.opens.as_mut().unwrap().page.clone_from(page);
        drop(world);
        let out = desk.does(&[("choose", "Photo", PATH), ("press", "return", "")]);
        assert!(desk.record().is_empty(), "{}", out.text);
        out.text.split("Window now").next().unwrap().to_owned()
    };
    let evil = Some(Place::page("https://evil.example.net/", None));
    let untold = choose(&None, false, true);
    assert!(untold.contains("Don't press it again: ask the person to look"), "{untold}");
    assert!(!untold.contains("files"), "{untold}");
    assert_eq!(untold, choose(&evil, false, true));
    let every = choose(&None, true, true);
    assert!(every.contains("A window for files came"), "{every}");
    for all in [false, true] {
        let none = choose(&None, all, false);
        assert!(none.contains("no window for files came up"), "{none}");
    }
}
