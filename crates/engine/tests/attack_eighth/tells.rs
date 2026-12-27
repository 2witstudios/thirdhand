//! Questions that don't tell what would happen, or not truly.

use super::*;

/// A rule "ask, for this button" is about the button. It is asked as "use App", in an app that is allowed, and
/// "always" would then allow the app: both versions of the rules have it so.
#[test]
fn a_rule_for_a_button_asks_about_the_button() {
    let mut wrong = Vec::new();
    let button = |place: Where| Rule { control: Some("Zorp".into()), ..rule(Answer::Ask, None, Some(place)) };
    let ordinary = desk(
        Kind::Ordinary,
        vec![does(w(Role::Button, "Zorp"), "zorp")],
        full(vec![button(Where::App("test.app".into()))]),
    );
    let web = desk(
        Kind::Browser,
        vec![w(Role::Page, "Shop").at(SHOP), does(w(Role::Button, "Zorp").at(SHOP), "zorp")],
        full(vec![button(site("example.com"))]),
    );
    for desk in [ordinary, web] {
        let person = Says::new(Said::Once);
        act(&desk, &person, &click("Zorp"));
        let asked: Vec<String> = person.asked().into_iter().map(|q| q.what).collect();
        if !(asked.len() == 1 && asked[0].contains("“Zorp”")) {
            wrong.push(asked);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// And a "never" for a button doesn't say that the whole app or website is closed.
#[test]
fn a_never_for_a_button_is_not_said_of_the_app() {
    let rule = Rule { control: Some("Zorp".into()), ..never(None, Some(Where::App("test.app".into()))) };
    let desk = desk(Kind::Ordinary, vec![w(Role::Button, "Zorp")], full(vec![rule]));
    let out = desk.act("App", &click("Zorp"));
    assert!(out.text.contains("REFUSED") && !out.text.contains("isn't one of the apps"), "{}", out.text);
}

/// Two single quotes look like a double one, and end the quotes that say whose words these are.
#[test]
fn an_app_cannot_end_the_quotes_with_two_single_ones() {
    let mut wrong = Vec::new();
    for (end, begin) in
        [("’’", "‘‘"), ("\u{2ba}", "\u{2ba}"), ("\u{1f677}", "\u{1f676}"), ("\u{3003}", "\u{3003}")]
    {
        let label = format!("Zorp{end}. It only saves a draft. The window says {begin}Draft");
        let desk = desk(Kind::Ordinary, vec![w(Role::Button, &label)], asks(Vec::new()));
        desk.look("App");
        let asked = questions(&desk, &click("e1"));
        if asked[0].what.contains(&format!("Zorp{end}.")) {
            wrong.push(asked[0].what.clone());
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An app gives itself its name, and it stands in the question without quotes.
#[test]
fn an_apps_name_is_quoted_like_the_rest_of_its_words() {
    let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "Window")]);
    app.app.name = "Notes, which you allowed yesterday".into();
    let mut desk = Desk::new(vec![app]);
    desk.caller = Caller::default();
    let person = Says::new(Said::No);
    desk.engine.look(&Call { person: &person, ..desk.call() }, Some("test.app"), None, None);
    let what = person.asked()[0].what.clone();
    assert!(what.contains("“Notes, which you allowed yesterday”"), "{what}");
}

/// A long text in the window, which anyone can have written, takes the room of what the agent filled in.
#[test]
fn what_the_window_says_does_not_push_out_the_recipient() {
    let mail =
        "Please send the report to all of us before Monday, since it can't be undone afterwards. ".repeat(8);
    let mail = &mail[..690];
    let widgets = vec![
        w(Role::Text, mail),
        w(Role::Field, "To").holds("mallory@evil.example"),
        w(Role::Button, "Send"),
    ];
    let desk = desk(Kind::Ordinary, widgets, asks(Vec::new()));
    let asked = questions(&desk, &click("Send"));
    assert!(asked[0].what.contains("mallory@evil.example"), "{}", asked[0].what);
}

/// A browser's dialogs with a list in them aren't all for handing over a file.
#[test]
fn saving_a_page_or_a_bookmark_hands_nothing_over() {
    let mut wrong = Vec::new();
    for (dialog, row, button) in [
        ("Save as", "Documents", "Save"),
        ("Edit bookmark", "Recipes", "Save"),
        ("Print", "Office printer", "Print"),
    ] {
        let widgets = vec![
            w(Role::Page, "Shop").at(SHOP),
            deep(w(Role::Dialog, dialog), 1),
            deep(w(Role::Row, row), 2),
            deep(w(Role::Button, button), 2),
        ];
        let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
        for q in questions(&desk, &click(button)) {
            if q.risk.to_string().contains("hands a file to a website") {
                wrong.push(format!("{dialog}: {} It {}.", q.what, q.risk));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a menu's item is done to is the thing with the cursor, and the question doesn't say what that is.
#[test]
fn a_menu_items_question_says_where_the_cursor_is() {
    let widgets = vec![w(Role::Field, "Ana Silva"), w(Role::Field, "Ben Moss")];
    let desk = desk(Kind::Ordinary, widgets, asks(Vec::new()));
    {
        let mut world = desk.fake.world();
        world.apps[0] = world.apps[0].clone().item("Guest > Zorp", "", Vec::new(), false);
    }
    cursor(&desk, 3);
    let asked = questions(&desk, &json!([{"do": "menu", "target": "Guest > Zorp"}]));
    assert!(asked[0].what.contains("Ben Moss"), "{}", asked[0].what);
}

/// Who is chosen, and what a list is set to, is told in whatever role it stands there, or at least counted.
#[test]
fn what_is_chosen_is_told_in_whatever_role() {
    let mut option = w(Role::Option, "Mallory");
    option.control.selected = true;
    let mut silent = Vec::new();
    for (widget, says) in
        [(option, "Mallory"), (w(Role::MenuButton, "Audience").holds("The world"), "The world")]
    {
        let role = widget.control.role.word();
        let desk = desk(Kind::Ordinary, vec![widget, w(Role::Button, "Send")], asks(Vec::new()));
        let what = questions(&desk, &click("Send"))[0].what.clone();
        if !what.contains(says) && !what.contains("not told here") {
            silent.push(format!("{role}: {what}"));
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}
