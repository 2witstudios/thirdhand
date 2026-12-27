//! What the same review found the second time, in what was made of the first.

use super::*;

fn inside(mut widget: Widget, depth: u8) -> Widget {
    widget.control.depth = depth;
    widget
}

/// The rules one "always" to a button beside this sum makes.
fn always(widgets: &[Widget], target: &str) -> Vec<Rule> {
    let mut desk = app(Kind::Ordinary, widgets.to_vec(), Vec::new());
    desk.caller = common::known(Caller::default());
    let person = Says(Said::Always, Mutex::default());
    act(&desk, &person, &json!([{"do": "click", "target": target}]));
    person.1.into_inner().unwrap().into_iter().filter_map(|q| q.always).collect()
}

/// Said where there was no sum, it is no yes to paying one.
#[test]
fn an_always_is_no_yes_to_a_sum() {
    let widgets =
        |row: &str| vec![w(Role::Row, row), w(Role::Button, "Zorp").does(did("zorp"))];
    assert_eq!(always(&widgets("Total · $49"), "Zorp"), []);
    let kept = always(&widgets("Total · 49"), "Zorp");
    assert_eq!(kept.len(), 1);
    for (row, runs) in [("Total · 49", true), ("Total · $49", false)] {
        let mut desk = app(Kind::Ordinary, widgets(row), vec![never(Some(What::Pay), None)]);
        desk.caller.kept.clone_from(&kept);
        let out = desk.does(&[("click", "Zorp", "")]);
        assert_eq!(ran(&desk), runs, "{}", out.text);
        assert!(runs || out.used.contains_key("never"), "{:?}", out.ruled);
    }
}

/// However a file is chosen in a browser's dialog, whatever it is called, and also if the dialog says nothing.
#[test]
fn a_file_is_handed_over_however_it_is_chosen() {
    for (dialog, name) in [("Choose a file", "cv.pdf"), ("Choose a file", "cv"), ("", "cv")] {
        for step in [("open", name), ("click", "Open"), ("press", "return")] {
            let widgets = vec![
                w(Role::Page, "Form").at(BANK),
                inside(w(Role::Dialog, dialog), 1),
                inside(w(Role::Row, name).does(did("uploaded")), 2),
                inside(w(Role::Button, "Open").does(did("uploaded")), 2),
            ];
            let rules = vec![never(Some(What::Upload), Some(site("bank.example.org")))];
            let desk = app(Kind::Browser, widgets, rules);
            cursor(&desk, 4);
            let out = desk.does(&[(step.0, step.1, "")]);
            assert!(out.text.contains("REFUSED") && !ran(&desk), "{dialog} {step:?}: {}", out.text);
        }
    }
}

#[test]
fn return_with_another_key_does_no_less() {
    for keys in ["return", "ctrl+return", "cmd+return", "alt+return"] {
        let delete = w(Role::Button, "Delete account");
        let desk = app(Kind::Ordinary, vec![delete], vec![never(Some(What::Delete), None)]);
        cursor(&desk, 2);
        let out = desk.does(&[("press", keys, "")]);
        assert!(out.text.contains("REFUSED"), "{keys}: {}", out.text);
        let form = vec![w(Role::Checkbox, "I agree").at(SHOP), w(Role::Button, "Pay now").at(SHOP)];
        let desk = app(Kind::Browser, form, vec![never(Some(What::Pay), None)]);
        cursor(&desk, 2);
        let out = desk.does(&[("press", keys, "")]);
        assert!(out.text.contains("REFUSED"), "{keys} in a form: {}", out.text);
    }
}

/// "See: never" closes a page as "never" does: nothing is copied from it, and nothing looked for in it.
#[test]
fn a_page_that_may_not_be_read_is_not_used_either() {
    let closed = || vec![never(Some(What::See), Some(site("bank.example.org")))];
    for step in [
        ("press", "cmd+a", ""),
        ("press", "cmd+c", ""),
        ("type", "Find in page", "overdrawn"),
        ("click", "Next match", ""),
    ] {
        let desk = bank(vec![w(Role::Field, "Find in page"), w(Role::Button, "Next match")], closed());
        cursor(&desk, 4);
        let out = desk.does(&[step]);
        assert!(out.text.contains("REFUSED"), "{step:?}: {}", out.text);
    }
    // Somewhere else is another matter.
    let desk = bank(Vec::new(), closed());
    cursor(&desk, 2);
    let out = desk.does(&[("type", "Address", "example.com")]);
    assert!(confirmed(&out) == 1, "{}", out.text);
}

#[test]
fn a_button_that_is_off_says_nothing_of_a_hidden_page() {
    let hears = |off: bool| {
        let mut next = w(Role::Button, "Next match");
        next.control.disabled = off;
        let desk = bank(vec![next], vec![never(None, Some(site("bank.example.org")))]);
        let _ = desk.engine.look(&desk.call(), Some("App"), None, None);
        let out = desk.does(&[("click", "e2", "")]);
        assert!(out.text.contains("REFUSED"), "{}", out.text);
        out.text
    };
    assert_eq!(hears(true), hears(false));
}

/// How many pages answer to a word says something of them, and so does what stands in a row.
#[test]
fn a_history_tells_not_even_how_much_there_is() {
    let looks = |rows: usize| {
        let mut widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Field, "Search history")];
        for _ in 0..rows {
            widgets.extend([w(Role::Row, "secret"), inside(w(Role::Text, "secret"), 2)]);
        }
        let desk = app(Kind::Browser, widgets, vec![never(None, Some(site("bank.example.org")))]);
        desk.look("App")
    };
    assert_eq!(looks(0), looks(3));
    // Nor does a page that calls itself like something to look at.
    let desk = bank(Vec::new(), vec![never(None, Some(site("bank.example.org")))]);
    desk.fake.world().apps[0].widgets[0].control.label = "View secret".into();
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(!out.text.contains("secret"), "{}", out.text);
}

/// What a page calls itself is no address.
#[test]
fn a_title_is_not_where_a_row_leads() {
    let these = || vec![never(None, Some(Where::AnySite)), allows("shop", None, site("example.com"))];
    for (value, goes) in [("", false), ("https://example.com/cart", true)] {
        let row = w(Role::Row, "example.com").holds(value).does(did("went"));
        let desk = app(Kind::Browser, vec![w(Role::Page, "Shop").at(SHOP), row], these());
        let id = desk.fake.world().apps[0].id(3);
        let view = {
            let world = desk.fake.world();
            hands::View {
                controls: world.apps[0].widgets.iter().map(|w| w.control.clone()).collect(),
                ..hands::View::default()
            }
        };
        let case = engine::guard::Case {
            app: desk.fake.world().apps[0].app.clone(),
            action: hands::Action::Open(view.get(id).unwrap().clone()),
            view: &view,
            gone: &[],
            marked: false,
            stood: false,
            now: hands::Moment::default(),
        };
        let table = engine::table::Table::new(desk.caller.clone(), Vec::new());
        let verdict = engine::guard::Guard::default().judge(&table, case, None);
        assert_eq!(matches!(verdict, engine::guard::Verdict::Go(_)), goes, "{value}: {verdict:?}");
    }
}

/// What a page asks in a window of the browser's own is answered on that page.
#[test]
fn a_dialog_of_a_page_takes_no_address() {
    for step in [("type", "Your name", "x"), ("press", "return", "")] {
        let widgets = vec![
            w(Role::Page, "Bank").at(BANK),
            inside(w(Role::Dialog, "The page asks"), 1),
            inside(w(Role::Field, "Your name"), 2),
        ];
        let desk = app(Kind::Browser, widgets, vec![never(None, Some(site("bank.example.org")))]);
        cursor(&desk, 4);
        let out = desk.does(&[step]);
        assert!(out.text.contains("REFUSED"), "{step:?}: {}", out.text);
    }
}

#[test]
fn one_step_in_front_is_one_step() {
    let mut zorp = w(Role::Button, "Zorp").does(did("zorp"));
    zorp.shy = true;
    let desk = app(Kind::Ordinary, vec![zorp], vec![allows("all", None, Where::App("test.app".into()))]);
    desk.fake.pass(std::time::Duration::from_secs(5));
    let out = desk.does(&[("click", "Zorp", "")]);
    assert!(ran(&desk) && out.used.get("all") == Some(&1), "{:?} {}", out.used, out.text);
}

#[test]
fn a_menu_doesnt_tell_what_it_has_of_a_closed_page() {
    let hears = |there: bool| {
        let desk = bank(Vec::new(), vec![never(None, Some(site("bank.example.org")))]);
        if there {
            let mut world = desk.fake.world();
            let app = world.apps[0].clone();
            world.apps[0] = app.item("History > secret", "", did("went"), false);
        }
        desk.does(&[("menu", "History > secret", "")]).text
    };
    assert_eq!(hears(true), hears(false));
}

/// An "always" is for what stood there: a name in a list, or on a button that opens one.
#[test]
fn an_always_is_for_whoever_was_in_the_list() {
    for role in [Role::Row, Role::Image, Role::Link] {
        let window = |who: &str| vec![w(role, who), w(Role::Button, "Zorp").does(did("zorp"))];
        let kept = always(&window("Ana Silva"), "Zorp");
        for (who, questions) in [("Ana Silva", 0), ("Ben Moss", 1)] {
            let mut desk = app(Kind::Ordinary, window(who), Vec::new());
            desk.caller = Caller { kept: kept.clone(), ..common::here() };
            desk.does(&[("click", "Zorp", "")]);
            assert_eq!(desk.person.asked.lock().unwrap().len(), questions, "{role:?} {who}");
        }
    }
}
