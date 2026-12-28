//! What may go to a window in which the agent has used nothing yet: a few keys, and menu items that touch nothing there. To
//! save there is asked about, since it keeps what the person did.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use common::Desk;
use common::odd::Odd;
use engine::rules::{Answer, Caller, Level, Rule, What, Where, Whose};
use engine::{Engine, Limits};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Hands, Id, Kind, Moment, Role};

/// Each step that went, and whether it may go first: if so, when the agent was last shown the app.
type Went = Arc<Mutex<Vec<Option<Moment>>>>;

fn desk(kind: Kind, items: &[(&str, &str)], level: Level) -> (Desk, Went) {
    let widgets = vec![w(Role::Window, "Rent.txt"), w(Role::Area, "Text"), w(Role::Button, "Bold")];
    let mut app = FakeApp::new(1, "Notes", widgets);
    app.app.kind = kind;
    for (item, keys) in items {
        app = app.item(item, keys, vec![Does::Record("done".into())], false);
    }
    let mut desk = Desk::new(vec![app]);
    let went = Went::default();
    let mut odd = Odd::new(&desk.fake);
    let seen = Arc::clone(&went);
    odd.act = Box::new(move |fake, permit, until| {
        seen.lock().unwrap().push(permit.first());
        fake.act(permit, until)
    });
    desk.engine = Engine::new(Arc::new(odd), Limits::default());
    desk.caller = common::known(Caller::at(level));
    desk.person.yes.store(true, Ordering::SeqCst);
    (desk, went)
}

/// Whether this step may go to a window that the agent was shown and has used nothing in. It is done here: it is for the
/// platform to refuse it.
fn first(kind: Kind, items: &[(&str, &str)], step: (&str, &str)) -> bool {
    let (desk, went) = desk(kind, items, Level::Full);
    let _ = desk.look("Notes");
    let text = desk.does(&[(step.0, step.1, "")]).text;
    let went = went.lock().unwrap();
    assert!(!went.is_empty(), "{step:?}: {text}");
    went.iter().all(Option::is_some)
}

#[test]
fn a_few_keys_may_go_first() {
    use Kind::{Browser, Files, Messenger, Ordinary};
    for (keys, not_in) in [
        ("s", &[][..]),
        ("shift+s", &[]),
        ("p", &[]),
        ("n", &[]),
        ("f", &[Messenger]),
        ("o", &[Messenger, Files]),
    ] {
        for kind in [Ordinary, Browser, Files, Messenger] {
            for with in ["cmd", "ctrl"] {
                let goes = first(kind, &[], ("press", &format!("{with}+{keys}")));
                assert_eq!(goes, !not_in.contains(&kind), "{with}+{keys} {kind:?}");
            }
        }
    }
    for keys in [
        "cmd+w",
        "cmd+a",
        "cmd+z",
        "cmd+q",
        "cmd+b",
        "cmd+r",
        "cmd+t",
        "cmd+alt+s",
        "cmd+ctrl+s",
        "cmd+shift+p",
        "cmd+shift+n",
        "cmd+shift+f",
        "cmd+shift+o",
        "escape",
        "tab",
        "down",
        "right",
        "f5",
    ] {
        assert!(!first(Ordinary, &[], ("press", keys)), "{keys}");
    }
}

/// The keys decide, whatever the menu calls them.
#[test]
fn a_key_is_asked_about_before_its_menu_item_is() {
    assert!(first(Kind::Ordinary, &[("Edit > Find > Find…", "cmd+f")], ("press", "cmd+f")));
    assert!(!first(Kind::Ordinary, &[("View > Big", "cmd+b")], ("press", "cmd+b")));
    assert!(!first(Kind::Messenger, &[("View > Find", "cmd+f")], ("press", "cmd+f")));
    // The step after it is judged by itself.
    let (desk, went) = desk(Kind::Ordinary, &[("Edit > Find", "cmd+f"), ("Edit > Paste", "")], Level::Full);
    let _ = desk.look("Notes");
    desk.does(&[("press", "cmd+f", ""), ("menu", "Edit > Find", "")]);
    let may: Vec<bool> = went.lock().unwrap().iter().map(Option::is_some).collect();
    assert_eq!(may, [true, false]);
}

/// Where the agent has used something it is as ever, also once the person was there after that.
#[test]
fn nothing_goes_first_where_the_agent_used_something() {
    let (desk, went) = desk(Kind::Ordinary, &[], Level::Full);
    let _ = desk.look("Notes");
    desk.does(&[("press", "cmd+p", ""), ("click", "Bold", ""), ("press", "cmd+p", "")]);
    desk.does(&[("press", "cmd+p", "")]);
    let may: Vec<bool> = went.lock().unwrap().iter().map(Option::is_some).collect();
    assert_eq!(may, [true, false, false, false]);
}

/// So a platform knows for which the cursor has to be the agent's first: for every other one. An item with a name that says nothing of
/// what it does counts as one of these.
#[test]
fn what_goes_beside_the_cursor_is_told_wherever_the_agent_worked() {
    let (mut desk, _) = desk(Kind::Ordinary, &[("Format > Bigger", ""), ("File > Wobble", "")], Level::Full);
    let went = Arc::new(Mutex::new(Vec::new()));
    let (mut odd, seen) = (Odd::new(&desk.fake), Arc::clone(&went));
    odd.act = Box::new(move |fake, permit, until| {
        seen.lock().unwrap().push(permit.beside_cursor());
        fake.act(permit, until)
    });
    desk.engine = Engine::new(Arc::new(odd), Limits::default());
    let _ = desk.look("Notes");
    desk.does(&[
        ("press", "cmd+s", ""),
        ("click", "Bold", ""),
        ("press", "cmd+s", ""),
        ("press", "cmd+b", ""),
    ]);
    desk.does(&[("menu", "Format > Bigger", ""), ("menu", "File > Wobble", "")]);
    assert_eq!(*went.lock().unwrap(), [true, false, true, false, false, true]);
}

#[test]
fn a_menu_item_that_touches_nothing_there_may_go_first() {
    use Kind::{Files, Messenger, Ordinary};
    for (kind, item, goes) in [
        (Ordinary, "Build > Build", true),
        (Ordinary, "Product > Archive", true),
        (Ordinary, "File > Save", true),
        (Ordinary, "File > New", true),
        (Ordinary, "View > Zoom In", true),
        (Ordinary, "Edit > Copy", false),
        (Ordinary, "Bearbeiten > Kopieren", false),
        (Ordinary, "Edit > Find > Replace All", false),
        (Ordinary, "Search > Replace All", false),
        (Ordinary, "Tools > Undo Typing", false),
        (Ordinary, "Format > Bold", false),
        (Ordinary, "Table > Add Row", false),
        (Ordinary, "Tools > Text > Upper Case", false),
        (Ordinary, "Notes > Services > Look Up", false),
        (Ordinary, "File > Close", false),
        (Ordinary, "Window > Close all windows", false),
        (Ordinary, "Datei > Tab schließen", false),
        (Ordinary, "Tools > \u{200b}", false),
        (Ordinary, "\u{200b} > Build", false),
        (Messenger, "Message > Archive", false),
        (Messenger, "File > Save", false),
        (Messenger, "File > New Message", true),
        (Messenger, "View > Zoom In", true),
        (Files, "File > Rename", false),
        (Files, "File > New Folder", true),
        (Files, "File > New Folder with Selection", false),
        (Files, "Window > Zoom", true),
    ] {
        assert_eq!(first(kind, &[(item, "")], ("menu", item)), goes, "{kind:?} {item}");
    }
}

/// Nothing else may, and nothing at all where the agent was shown nothing.
#[test]
fn what_the_agent_was_not_shown_gets_nothing_first() {
    assert!(!first(Kind::Ordinary, &[], ("click", "Bold")));
    let (desk, went) = desk(Kind::Ordinary, &[], Level::Full);
    desk.does(&[("press", "cmd+p", "")]);
    assert_eq!(*went.lock().unwrap(), [None]);
    // That call's answer showed it.
    let shown = desk.fake.world().now;
    desk.does(&[("press", "cmd+p", "")]);
    let second = went.lock().unwrap()[1].unwrap();
    assert!(second <= shown, "{second:?} {shown:?}");
}

/// The engine's own looks within a call show the agent nothing, and what one agent was shown another wasn't.
#[test]
fn only_an_answer_to_this_agent_shows_it_something() {
    let (mut desk, went) = desk(Kind::Ordinary, &[], Level::Full);
    let whose = |name: &str| Caller {
        agent: Some(Whose::Agent("studio".into(), name.into())),
        ..Caller::at(Level::Full)
    };
    desk.caller = common::known(whose("one"));
    let _ = desk.look("Notes");
    let shown = desk.fake.world().now;
    desk.does(&[("wait", "Bold", ""), ("press", "cmd+n", ""), ("wait", "Bold", ""), ("press", "cmd+n", "")]);
    desk.caller = common::known(whose("two"));
    desk.does(&[("press", "cmd+n", "")]);
    let went = went.lock().unwrap();
    assert!(went[0].is_some_and(|at| at <= shown) && went[1] == went[0], "{went:?}");
    assert_eq!(went[2], None);
}

/// By key or by the menu, and the question says of which window and why.
#[test]
fn to_save_what_the_agent_did_not_touch_is_asked_about() {
    let save = [("File > Save", "cmd+s"), ("File > Print", "cmd+p")];
    for step in [("press", "cmd+s", ""), ("menu", "File > Save", "")] {
        let (desk, _) = desk(Kind::Ordinary, &save, Level::Ask);
        let text = desk.does(&[step]).text;
        let asked = std::mem::take(&mut *desk.person.asked.lock().unwrap());
        assert_eq!(asked.len(), 1, "{step:?}: {text}");
        assert_eq!(asked[0].window, "Rent.txt");
        assert!(
            asked[0].first.contains("this agent has used nothing there yet: it saves what you did"),
            "{asked:?}"
        );
        assert!(asked[0].always.is_none() && asked[0].for_job.is_none(), "{asked:?}");
        assert_eq!(desk.record(), ["done"], "{text}");
        // What saved it was no use of that window. Once the agent has used something there it is as ever.
        desk.does(&[step]);
        assert_eq!(std::mem::take(&mut *desk.person.asked.lock().unwrap()).len(), 1, "{step:?}");
        desk.does(&[("type", "Text", "Ana"), step]);
        assert!(desk.person.asked.lock().unwrap().is_empty(), "{step:?}");
    }
    let (desk, _) = desk(Kind::Ordinary, &save, Level::Ask);
    desk.does(&[("press", "cmd+p", "")]);
    assert!(desk.person.asked.lock().unwrap().iter().all(|q| !q.first.contains("used nothing")));
}

/// What saving there is asked about anyway stays in the question, and so does no "always" for it.
#[test]
fn a_page_that_the_agent_did_not_touch_gets_no_always() {
    let of = |used: bool| {
        let page = |c: Widget| c.at("https://example.com/post");
        let widgets =
            vec![w(Role::Window, "Posts"), page(w(Role::Page, "Post")), page(w(Role::Area, "Text"))];
        let mut app = FakeApp::new(1, "Pages", widgets);
        (app.app.kind, app.focus) = (Kind::Browser, Some(Id(1003)));
        let mut desk = Desk::new(vec![app]);
        desk.caller = common::known(Caller::at(Level::Ask));
        let steps = [("click", "Text", ""), ("press", "cmd+s", "")];
        let text = desk.does(&steps[usize::from(!used)..]).text;
        let mut asked = std::mem::take(&mut *desk.person.asked.lock().unwrap());
        assert_eq!(asked.len(), 1, "{text}");
        asked.remove(0)
    };
    let (used, not) = (of(true), of(false));
    assert!(used.always.is_some() && !used.first.contains("used nothing"), "{used:?}");
    assert!(not.always.is_none() && not.first.contains("used nothing"), "{not:?}");
}

/// Two windows of an app, with the cursor in the second. The agent has used something in the first.
fn two(second: bool, shy: bool) -> Desk {
    let show = |c: Widget| if second { c } else { c.hidden() };
    let widgets = vec![
        w(Role::Window, "Rent.txt"),
        w(Role::Button, "Bold"),
        show(w(Role::Window, "Letter.txt")),
        show(w(Role::Area, "Text")),
    ];
    let mut app = FakeApp::new(1, "Notes", widgets).item(
        "File > Save",
        "cmd+s",
        vec![Does::Record("saved".into())],
        shy,
    );
    (app.focus, app.mum) = (Some(Id(1004)), (!second).then_some(0));
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller::at(Level::Ask));
    desk.does(&[("click", "Bold", "")]);
    assert!(desk.person.asked.lock().unwrap().is_empty());
    desk
}

/// It is the window with the cursor that counts, and that the question names.
#[test]
fn what_was_used_in_another_window_says_nothing() {
    let desk = two(true, false);
    desk.does(&[("press", "cmd+s", "")]);
    let asked = desk.person.asked.lock().unwrap();
    assert!(asked.len() == 1 && asked[0].window == "Letter.txt", "{asked:?}");
    assert!(asked[0].first.contains("used nothing"), "{asked:?}");
}

/// Only in front does it show that the cursor is in another window than it seemed.
#[test]
fn in_front_it_is_looked_at_once_more() {
    let desk = two(false, true);
    desk.fake.world().coming = vec![Does::Show(3, true), Does::Show(4, true)];
    let text = desk.does(&[("press", "cmd+s", "")]).text;
    let asked = desk.person.asked.lock().unwrap();
    assert!(asked.iter().any(|q| q.first.contains("used nothing")), "{text}");
    assert!(desk.record().is_empty(), "{text}");
}

/// Its key is known, and so is that it keeps a draft.
#[test]
fn an_item_that_saves_under_another_name_is_asked_about() {
    for (item, keys, step) in [
        ("Datei > Zorp", "cmd+s", ("press", "cmd+s", "")),
        ("File > Zorp All", "ctrl+shift+s", ("press", "ctrl+shift+s", "")),
        ("File > Save as Draft", "", ("menu", "File > Save as Draft", "")),
    ] {
        let (desk, _) = desk(Kind::Ordinary, &[(item, keys)], Level::Ask);
        desk.does(&[step]);
        let asked = desk.person.asked.lock().unwrap();
        assert!(asked.len() == 1 && asked[0].first.contains("used nothing"), "{item}: {asked:?}");
        assert!(asked[0].always.is_none(), "{item}: {asked:?}");
    }
}

#[test]
fn what_one_agent_used_is_not_used_by_another() {
    let (mut desk, _) = desk(Kind::Ordinary, &[], Level::Ask);
    let whose = |name: &str| Caller {
        agent: Some(Whose::Agent("studio".into(), name.into())),
        ..Caller::at(Level::Ask)
    };
    for (name, steps, asks) in [
        ("one", &[("click", "Bold", ""), ("press", "cmd+s", "")][..], 0),
        ("two", &[("press", "cmd+s", "")], 1),
        ("one", &[("press", "cmd+s", "")], 0),
    ] {
        desk.caller = common::known(whose(name));
        let text = desk.does(steps).text;
        assert_eq!(std::mem::take(&mut *desk.person.asked.lock().unwrap()).len(), asks, "{name}: {text}");
    }
}

/// At Full it goes, and no rule of the person's is passed by it.
#[test]
fn at_full_it_goes_unless_a_rule_holds() {
    let rule = |answer, what| Rule { answer, ..common::allows("theirs", Some(what), Where::AnyApp) };
    for (rules, asks, saved) in [
        (vec![], 0, true),
        (vec![rule(Answer::Never, What::Change)], 0, false),
        (vec![rule(Answer::Ask, What::Change)], 1, true),
        (vec![rule(Answer::Never, What::Unclear)], 0, false),
    ] {
        let (mut desk, _) = desk(Kind::Ordinary, &[("File > Save", "cmd+s")], Level::Full);
        let mut caller = Caller::at(Level::Full);
        caller.layers[0].rules.extend(rules);
        desk.caller = common::known(caller);
        let text = desk.does(&[("press", "cmd+s", "")]).text;
        assert_eq!(desk.person.asked.lock().unwrap().len(), asks, "{text}");
        assert_eq!(!desk.record().is_empty(), saved, "{text}");
    }
}
