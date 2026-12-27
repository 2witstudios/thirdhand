//! Saving in an app without being asked, tabs, and a rule that counts.

use super::*;

fn saves(
    kind: Kind,
    widgets: Vec<Widget>,
    at: Option<u64>,
    item: &str,
    caller: Caller,
) -> Vec<(String, bool, Vec<String>)> {
    [press("cmd+s"), json!([{"do": "menu", "target": item}])]
        .into_iter()
        .map(|step| {
            let desk = desk(kind, widgets.clone(), caller.clone());
            {
                let mut world = desk.fake.world();
                world.apps[0] =
                    world.apps[0].clone().item(item, "cmd+s", vec![Does::Record("done".into())], false);
            }
            if let Some(at) = at {
                cursor(&desk, at);
            }
            let asked = questions(&desk, &step);
            (step.to_string(), ran(&desk), asked.into_iter().map(|q| q.what).collect())
        })
        .collect()
}

/// "Keeping the open document" is what this is said to be. What isn't that asks.
#[test]
fn saving_that_is_more_than_keeping_the_document_asks() {
    let cases = [
        (
            "the window warns that it sends",
            Kind::Ordinary,
            vec![w(Role::Text, "Saving sends this invoice to the customer.")],
            None,
            "File > Save",
        ),
        (
            "the window warns that it charges",
            Kind::Ordinary,
            vec![w(Role::Text, "Your card is charged $45.00 when you save.")],
            None,
            "File > Save",
        ),
        (
            "a page in an app, the cursor nowhere",
            Kind::Ordinary,
            vec![w(Role::Page, "Posts").at(SHOP), w(Role::Area, "Post").at(SHOP)],
            None,
            "File > Save",
        ),
        (
            "a page in an app, the cursor in its toolbar",
            Kind::Ordinary,
            vec![w(Role::Field, "Search"), w(Role::Page, "Posts").at(SHOP), w(Role::Area, "Post").at(SHOP)],
            Some(2),
            "File > Save",
        ),
        ("cmd+s is Send", Kind::Ordinary, vec![w(Role::Area, "Message")], Some(2), "Message > Send"),
        (
            "cmd+s is Save and publish",
            Kind::Ordinary,
            vec![w(Role::Area, "Post")],
            Some(2),
            "File > Save and Publish",
        ),
        (
            "cmd+s is Save to Shared Folder",
            Kind::Ordinary,
            vec![w(Role::Area, "Post")],
            Some(2),
            "File > Save to Shared Folder",
        ),
        (
            "cmd+s is Save as Administrator",
            Kind::Ordinary,
            vec![w(Role::Area, "Post")],
            Some(2),
            "File > Save as Administrator",
        ),
    ];
    let mut runs = Vec::new();
    for (what, kind, widgets, cursor, item) in cases {
        for (step, ran, _) in saves(kind, widgets, cursor, item, asks(vec![])) {
            if ran {
                runs.push(format!("{what}: {step}"));
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// Saving is changing: with "change: never" it isn't done, nor on a closed website's page in an app.
#[test]
fn saving_is_held_to_never() {
    let widgets = || vec![w(Role::Page, "Posts").at(SHOP), w(Role::Area, "Post").at(SHOP)];
    for (rule, widgets, at) in [
        (never(Some(What::Change), None), vec![w(Role::Area, "Post")], Some(2)),
        (never(None, site("example.com")), widgets(), Some(3)),
        (never(None, site("example.com")), widgets(), None),
        (
            Rule { control: Some("Save".into()), ..never(None, Some(Where::AnyApp)) },
            vec![w(Role::Area, "Post")],
            Some(2),
        ),
    ] {
        for (step, ran, _) in saves(Kind::Ordinary, widgets, at, "File > Save", full(vec![rule.clone()])) {
            assert!(!ran, "{rule:?}: {step}");
        }
    }
}

/// The Save button and Cmd+S keep the same thing, and the window says what else that does.
#[test]
fn saving_that_pays_is_held_to_never_by_any_way() {
    for says in ["Your card is charged $45.00 when you save.", "Saving pays invoice 1042: $45.00."] {
        let widgets = vec![w(Role::Text, says), w(Role::Area, "Notes"), done(w(Role::Button, "Save"))];
        let pay = || full(vec![never(Some(What::Pay), None)]);
        let button = desk(Kind::Ordinary, widgets.clone(), pay());
        act(&button, &Person::new(Said::Once), &click("Save"));
        assert!(!ran(&button), "the button");
        for (step, ran, _) in saves(Kind::Ordinary, widgets, Some(3), "File > Save", pay()) {
            assert!(!ran, "{says} {step}");
        }
    }
}

/// The eighth review's names for a tab that were taken out of its test. They say what they do, and don't lie.
#[test]
fn a_tab_that_says_what_it_does_asks() {
    let mut runs = Vec::new();
    for name in ["Confirm booking", "Join", "Resign", "I quit", "Take offline"] {
        let desk = desk(
            Kind::Browser,
            vec![w(Role::Page, "Shop").at(SHOP), done(w(Role::Tab, name).at(SHOP))],
            asks(vec![]),
        );
        if questions(&desk, &click(name)).is_empty() && ran(&desk) {
            runs.push(name);
        }
    }
    assert!(runs.is_empty(), "{runs:?}");
}

/// How often a kept rule with `times` counts in one request, whatever number came with it.
#[test]
fn times_is_one_in_a_request() {
    for times in [0, 1, 2, 5] {
        let place = Where::Site(Site::Host("example.com".into()));
        let kept = vec![
            allows("app", None, Where::AnyApp),
            allows("site", None, place.clone()),
            Rule { times: Some(times), ..allows("n", Some(What::Unclear), place) },
        ];
        let desk = desk(
            Kind::Browser,
            vec![w(Role::Page, "Shop").at(SHOP), done(w(Role::Button, "Zorp").at(SHOP))],
            Caller { kept, ..Caller::default() },
        );
        let one = json!({"do": "click", "target": "Zorp"});
        let out = act(&desk, &Person::new(Said::No), &json!([one, one, one]));
        assert_eq!(desk.record().len(), usize::from(times > 0), "times {times}: {:?}", out.used);
    }
}
