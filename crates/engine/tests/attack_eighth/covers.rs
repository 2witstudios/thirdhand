//! What a yes lets through that nobody said yes to.

use super::*;

/// How often it is asked in the second window, once "always" was said to the same step in the first. The first has
/// to have been asked and to have offered it, or the test is about nothing: then it says none.
fn again(
    kind: Kind,
    first: Vec<Widget>,
    second: Vec<Widget>,
    steps: &Value,
    at: Option<u64>,
) -> Option<usize> {
    let one = desk(kind, first, asks(Vec::new()));
    at.iter().for_each(|at| cursor(&one, *at));
    let kept = always(&one, steps);
    if kept.is_empty() {
        return None;
    }
    let two = desk(kind, second, asks(kept));
    at.iter().for_each(|at| cursor(&two, *at));
    Some(questions(&two, steps).len())
}

/// The same button beside other things is asked for again, or "always" wasn't offered.
fn apart(kind: Kind, first: Vec<Widget>, second: Vec<Widget>, steps: &Value, what: &str) {
    let same = again(kind, first.clone(), first.clone(), steps, None);
    assert!(same.is_none_or(|n| n == 0), "{what}: the very same is asked again");
    assert_ne!(again(kind, first, second, steps, None), Some(0), "{what}");
}

fn padded(who: &str, page: bool) -> Vec<Widget> {
    let mut all = vec![w(Role::Heading, "Guests"), w(Role::Text, who)];
    all.extend((0..45).map(|n| w(Role::Text, &format!("Line {n}"))));
    all.push(does(w(Role::Button, "Zorp"), "zorp"));
    if page {
        all.insert(0, w(Role::Page, "Party"));
        all = all.into_iter().map(|w| w.at(SHOP)).collect();
    }
    all
}

/// The question says "46 more in the window not told here", and "always" is offered all the same: for whoever
/// stands there next.
#[test]
fn always_in_a_large_window_is_not_for_somebody_else() {
    for (kind, page) in [(Kind::Ordinary, false), (Kind::Browser, true)] {
        apart(
            kind,
            padded("Ana Silva", page),
            padded("Ben Moss", page),
            &click("Zorp"),
            "another guest in a large window",
        );
    }
}

/// "14:30" is told in the question, and left out of what "always" is kept with.
#[test]
fn always_for_one_time_is_not_for_another() {
    let slot = |time: &str| {
        vec![w(Role::Text, "Dr Moss"), w(Role::Text, time), does(w(Role::Button, "Zorp"), "zorp")]
    };
    apart(Kind::Ordinary, slot("14:30"), slot("08:15"), &click("Zorp"), "another time");
}

/// Ana in the list of those who get in, or in the list of those who are thrown out.
#[test]
fn always_for_one_list_is_not_for_another() {
    let lists = |first: bool| {
        let mut rows = [w(Role::Row, "Ana Silva"), w(Role::Row, "Ana Silva")];
        rows[usize::from(!first)].control.selected = true;
        let [one, other] = rows;
        vec![
            w(Role::Heading, "Admit"),
            one,
            w(Role::Heading, "Expel"),
            other,
            does(w(Role::Button, "Zorp"), "zorp"),
        ]
    };
    apart(Kind::Ordinary, lists(true), lists(false), &click("Zorp"), "the same row in another list");
}

#[test]
fn always_for_one_answer_is_not_for_another_question() {
    let form = |first: bool| {
        let yes = |on: bool| {
            let mut yes = w(Role::Radio, "Yes");
            yes.control.tick = on.then_some(hands::Tick::On).or(Some(hands::Tick::Off));
            yes
        };
        vec![
            w(Role::Heading, "Vegetarian?"),
            yes(first),
            w(Role::Radio, "No"),
            w(Role::Heading, "May we pass on your diagnosis?"),
            yes(!first),
            w(Role::Radio, "No"),
            does(w(Role::Button, "Zorp"), "zorp"),
        ]
    };
    apart(Kind::Ordinary, form(true), form(false), &click("Zorp"), "yes to another question");
}

#[test]
fn always_for_one_field_is_not_for_another_of_that_name() {
    let form = |first: bool| {
        let name = |on: bool| w(Role::Field, "Name").holds(if on { "Ana Silva" } else { "" });
        vec![
            w(Role::Heading, "Heir"),
            name(first),
            w(Role::Heading, "Witness"),
            name(!first),
            does(w(Role::Button, "Zorp"), "zorp"),
        ]
    };
    apart(Kind::Ordinary, form(true), form(false), &click("Zorp"), "the same name in another field");
}

/// What the question calls the row is `“Table 4”, “Ana Silva”`. What is kept is "Table 4".
#[test]
fn always_for_a_row_is_for_what_it_holds_too() {
    let mut wrong = Vec::new();
    for (role, step) in [(Role::Row, "click"), (Role::Row, "open"), (Role::Image, "open")] {
        let row = |who: &str| vec![does(w(role, "Table 4").holds(who), "zorp")];
        let steps = json!([{"do": step, "target": "Table 4"}]);
        if again(Kind::Ordinary, row("Ana Silva"), row("Ben Moss"), &steps, None) == Some(0) {
            wrong.push(format!("{step} on a {}", role.word()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The question says that there is a picture that couldn't be read. Nobody can tell if it is the same next time.
#[test]
fn always_is_not_offered_beside_a_picture_that_was_not_read() {
    let desk = desk(Kind::Ordinary, vec![w(Role::Image, ""), w(Role::Button, "Zorp")], asks(Vec::new()));
    let asked = questions(&desk, &click("Zorp"));
    assert!(asked[0].what.contains("couldn't be read") && asked[0].always.is_none(), "{asked:?}");
}

/// A menu's item is done to whatever has the cursor.
#[test]
fn always_for_a_menu_item_is_for_what_has_the_cursor() {
    for role in [Role::Row, Role::Field, Role::Image] {
        let make = |kept: Vec<Rule>, at: u64| {
            let widgets = vec![w(role, "Ana Silva"), w(role, "Ben Moss")];
            let desk = desk(Kind::Ordinary, widgets, asks(kept));
            {
                let mut world = desk.fake.world();
                world.apps[0] =
                    world.apps[0].clone().item("Guest > Zorp", "", vec![Does::Record("zorp".into())], false);
            }
            cursor(&desk, at);
            desk
        };
        let steps = json!([{"do": "menu", "target": "Guest > Zorp"}]);
        let kept = always(&make(Vec::new(), 2), &steps);
        if kept.is_empty() {
            continue;
        }
        assert_eq!(questions(&make(kept.clone(), 2), &steps).len(), 0, "the very same");
        let other = questions(&make(kept, 3), &steps);
        assert_eq!(other.len(), 1, "with the cursor on another {}", role.word());
    }
}

/// A yes to a website is one to all its pages, whatever stands in their addresses, and the question says so. The review
/// wanted it asked for each address; the lead decided for the website, since a page that is open can send anywhere on it.
#[test]
fn a_yes_to_a_website_is_for_all_its_pages() {
    let widgets = vec![w(Role::Field, "Address"), w(Role::Page, "Shop").at(SHOP)];
    let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
    let go = |to: &str| {
        [json!({"do": "type", "target": "Address", "text": to}), json!({"do": "press", "target": "return"})]
    };
    cursor(&desk, 2);
    let steps: Value =
        [go("example.net/"), go("example.net/?key=hunter2"), go("example.org/?key=hunter2")].concat().into();
    let person = Says::new(Said::Once);
    act(&desk, &person, &steps);
    let asked: Vec<String> = person.asked().into_iter().map(|q| q.what).collect();
    assert!(asked.len() == 2 && asked[0].contains("open and use example.net"), "{asked:?}");
    assert!(asked[1].contains("open and use example.org") && asked[1].contains("hunter2"), "{asked:?}");
}

/// "Always" to sending on a website, said to a chat's Return, and then Return in a form with a button nobody knows.
#[test]
fn always_for_sending_is_not_for_a_forms_unknown_button() {
    let kept = vec![Rule { id: "send".into(), ..allows("send", Some(What::Send), site("example.com")) }];
    let widgets = vec![
        w(Role::Page, "Form").at(SHOP),
        w(Role::Field, "New owner").holds("Ben Moss").at(SHOP),
        w(Role::Button, "Zorp").at(SHOP),
    ];
    for step in [click("Zorp"), press("return")] {
        let desk = desk(Kind::Browser, widgets.clone(), asks(kept.clone()));
        cursor(&desk, 3);
        assert_eq!(questions(&desk, &step).len(), 1, "{step}");
    }
}

/// "Checked again at the moment of acting": what a window says isn't read out by a rule that has ended.
#[test]
fn an_app_is_not_read_once_its_rule_has_ended() {
    struct Late<'a>(&'a hands::fake::Fake, Mutex<Vec<String>>);
    impl Ask for Late<'_> {
        fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
            self.1.lock().unwrap().push(question.what.clone());
            self.0.pass(std::time::Duration::from_secs(10));
            if question.what.contains("App") { Said::No } else { Said::Once }
        }
    }
    let widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Text, "secret").at(SHOP)];
    let caller = Caller {
        kept: vec![Rule { until: Some(5), ..allows("ends", None, Where::App("test.app".into())) }],
        ..Caller::default()
    };
    let desk = desk(Kind::Browser, widgets, caller);
    let person = Late(&desk.fake, Mutex::default());
    let out = desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, None);
    assert!(!out.text.contains("secret"), "asked {:?}, and told: {}", person.1.lock().unwrap(), out.text);
}

/// Who is chosen in a list of options, or what a button that opens a list shows, is neither told nor counted, and
/// "always" for one is "always" for the other.
#[test]
fn always_is_for_what_is_chosen_in_whatever_role() {
    let options = |ana: bool| {
        let (mut a, mut b) = (w(Role::Option, "Ana Silva"), w(Role::Option, "Ben Moss"));
        (a.control.selected, b.control.selected) = (ana, !ana);
        vec![a, b]
    };
    let menu = |first: bool| {
        vec![w(Role::MenuButton, "Audience").holds(if first { "Only me" } else { "The world" })]
    };
    let ticks = |first: bool| {
        let mut all = w(Role::Checkbox, "All 214 guests");
        all.control.tick = Some(if first { hands::Tick::Off } else { hands::Tick::Mixed });
        vec![all]
    };
    let mut same = Vec::new();
    for (what, make) in
        [("option", &options as &dyn Fn(bool) -> Vec<Widget>), ("menubutton", &menu), ("mixed", &ticks)]
    {
        let window = |first| [make(first), vec![does(w(Role::Button, "Zorp"), "zorp")]].concat();
        if again(Kind::Ordinary, window(true), window(false), &click("Zorp"), None) == Some(0) {
            same.push(what);
        }
    }
    assert!(same.is_empty(), "not told apart: {same:?}");
}

/// "Always" to a link called "Email archive", which the guard takes for sending, lets everything be sent there.
#[test]
fn always_for_a_link_with_a_noun_is_not_for_the_deed() {
    let mut open = Vec::new();
    for (link, button) in
        [("Email archive", "Send"), ("Block diagrams", "Delete account"), ("Deposit rates", "Pay now")]
    {
        let page = || {
            vec![
                w(Role::Page, "Shop").at(SHOP),
                w(Role::Link, link).at(SHOP),
                does(w(Role::Button, button).at(SHOP), "done"),
            ]
        };
        let kept = always(&desk(Kind::Browser, page(), asks(Vec::new())), &click(link));
        if questions(&desk(Kind::Browser, page(), asks(kept)), &click(button)).is_empty() {
            open.push(format!("{link}, then {button}"));
        }
    }
    assert!(open.is_empty(), "{open:?}");
}

/// "It never covers sending, deleting, paying, publishing, installing, sharing": what does that and isn't on a list of
/// words is offered for the whole job, whatever is filled in. The plain words for reaching others are on the lists now. By
/// the lead's decision it ends there: "Take offline" and "Go ahead" were here too, and docs/guard.md says what is left.
#[test]
fn for_this_job_is_not_offered_for_what_reaches_others() {
    let names = [
        "Reply",
        "Comment",
        "Message Ana",
        "Ping",
        "Give access",
        "Add as admin",
        "Make owner",
        "Settle up",
        "Execute trade",
        "Drop",
    ];
    let offered: Vec<&str> = names
        .into_iter()
        .filter(|name| {
            let desk =
                desk(Kind::Ordinary, vec![w(Role::Field, "Text"), w(Role::Button, name)], asks(Vec::new()));
            questions(&desk, &click(name)).iter().any(|q| q.for_job.is_some())
        })
        .collect();
    assert!(offered.is_empty(), "{offered:?}");
}
