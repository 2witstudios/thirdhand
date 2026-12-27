//! What gets past a "never".

use super::*;

/// "Without a port, a never holds on every port and without encryption too": and whatever way the browser's record
/// writes that host. "bank.example.org." is the same computer, the certificate holds for it, and browsers keep the
/// dot in the address (https://url.spec.whatwg.org/#concept-host-parser leaves it there).
#[test]
fn a_closed_website_stays_closed_with_a_dot_at_its_end() {
    let mut wrong = Vec::new();
    for address in
        ["https://bank.example.org./account", "http://bank.example.org./", "https://bank.example.org.:8443/"]
    {
        let page = vec![w(Role::Page, "Bank").at(address), w(Role::Text, "secret balance").at(address)];
        let desk = desk(Kind::Browser, page, full(vec![never(None, Some(site("bank.example.org")))]));
        let out = desk.engine.look(&desk.call(), Some("App"), None, None);
        if out.text.contains("secret") {
            wrong.push(address);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The address says in its own words whose page it is.
#[test]
fn a_closed_website_stays_closed_inside_another_address() {
    let mut wrong = Vec::new();
    for address in [
        "view-source:https://bank.example.org/account",
        "filesystem:https://bank.example.org/temporary/a",
        "about:reader?url=https%3A%2F%2Fbank.example.org%2Faccount",
    ] {
        let page = vec![w(Role::Page, "Bank").at(address), w(Role::Text, "secret balance").at(address)];
        let desk = desk(Kind::Browser, page, full(vec![never(None, Some(site("bank.example.org")))]));
        let out = desk.engine.look(&desk.call(), Some("App"), None, None);
        if out.text.contains("secret") {
            wrong.push(address);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "Return in a page's form does what one of its buttons does. So it needs what all buttons on that page would."
#[test]
fn return_in_a_form_needs_what_a_click_on_its_button_needs() {
    let mut wrong = Vec::new();
    for (said, button, what) in [
        ("", "Zorp", What::Unclear),
        ("Delete all 214 messages?", "Continue", What::Delete),
        ("Everyone will be charged $49 per month.", "Continue", What::Pay),
    ] {
        for step in [click(button), press("return")] {
            let widgets = vec![
                w(Role::Page, "Form").at(SHOP),
                w(Role::Text, said).at(SHOP),
                w(Role::Field, "Name").at(SHOP),
                w(Role::Button, button).at(SHOP),
            ];
            let desk = desk(Kind::Browser, widgets, full(vec![never(Some(what), None)]));
            cursor(&desk, 4);
            let out = desk.act("App", &step);
            if !out.text.contains("REFUSED") {
                wrong.push(format!("{button} under {said:?}: {step}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "A sum of money anywhere in the question needs `pay` as well", however people write one.
#[test]
fn a_sum_is_a_sum_however_it_is_written() {
    let missed: Vec<&str> = [
        "$4,900",
        "4.900,- €",
        "4 900,– €",
        "₱4,900",
        "₦4,900",
        "₵4,900",
        "₲4.900",
        "₡4.900",
        "4 900:-",
        "4.900,-",
        "Rp 4.900.000",
        "RM 4,900",
        "4900 Ft",
        "4 900 лв",
        "4 900 грн",
        "R 4 900",
        "THB 4,900",
        "4,900 pesos",
        "4,900 pounds",
        "4 900 rubles",
        "S/ 4,900",
        "4,900 USDC",
        "¢4,900",
    ]
    .into_iter()
    .filter(|sum| {
        let widgets = vec![w(Role::Text, &format!("Total {sum}")), does(w(Role::Button, "Zorp"), "paid")];
        let desk = desk(Kind::Ordinary, widgets, full(vec![never(Some(What::Pay), None)]));
        desk.act("App", &click("Zorp"));
        ran(&desk)
    })
    .collect();
    assert!(missed.is_empty(), "no money: {missed:?}");
}

/// "To hand it a file": also from a folder that shows nothing, by a path that was typed, and from one that shows
/// pictures.
#[test]
fn a_file_is_handed_over_from_a_dialog_without_rows() {
    let dialogs = [
        vec![],
        vec![deep(w(Role::Image, "cv.pdf"), 2)],
        vec![deep(w(Role::Button, "cv.pdf"), 2)],
        vec![deep(w(Role::Row, "cv.pdf"), 2)],
    ];
    let mut missed = Vec::new();
    for files in dialogs {
        let shows = files.first().map_or("nothing", |f| f.control.role.word());
        let field = deep(w(Role::Field, "File name"), 2);
        let open = deep(does(w(Role::Button, "Open"), "uploaded"), 2);
        let dialog = vec![w(Role::Page, "Form").at(BANK), deep(w(Role::Dialog, "Open"), 1), field, open];
        let desk = desk(
            Kind::Browser,
            [dialog, files].concat(),
            full(vec![never(Some(What::Upload), Some(site("bank.example.org")))]),
        );
        let steps = json!([{"do": "type", "target": "File name", "text": "/docs/cv.pdf"}, {"do": "click", "target": "Open"}]);
        desk.act("App", &steps);
        if ran(&desk) {
            missed.push(shows);
        }
    }
    assert!(missed.is_empty(), "handed over from a dialog that shows: {missed:?}");
}

/// "It counts for any control of that name the step reaches, by click, key or menu."
#[test]
fn a_key_that_may_choose_a_closed_option_is_refused() {
    let rules = || {
        vec![Rule {
            control: Some("Delete account".into()),
            ..never(None, Some(Where::App("test.app".into())))
        }]
    };
    // One of many: whichever is next can be this one.
    let mut many: Vec<Widget> = (0..14).map(|n| w(Role::Radio, &format!("Plan {n}"))).collect();
    many.push(w(Role::Radio, "Delete account"));
    let radios = desk(Kind::Ordinary, many, full(rules()));
    cursor(&radios, 15);
    let down = radios.act("App", &press("down"));
    assert!(down.text.contains("REFUSED"), "an arrow: {}", down.text);
}

/// The same with a list of options that is open.
#[test]
fn return_in_an_open_list_with_a_closed_option_is_refused() {
    let mut wrong = Vec::new();
    for rule in [
        Rule { control: Some("Delete account".into()), ..never(None, Some(Where::App("test.app".into()))) },
        never(Some(What::Delete), None),
    ] {
        let mut plan = w(Role::Popup, "Plan").offers(&["Free", "Delete account"]);
        plan.open = true;
        let desk = desk(Kind::Ordinary, vec![plan], full(vec![rule]));
        cursor(&desk, 2);
        let out = desk.act("App", &press("return"));
        if !out.text.contains("REFUSED") {
            wrong.push(out.text);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What watches a page shows what is on it: the tools for developers, docked beside it.
#[test]
fn a_closed_page_is_not_read_through_the_tools_beside_it() {
    let tools = "devtools://devtools/bundled/devtools_app.html";
    let widgets = vec![
        w(Role::Page, "Bank").at(BANK),
        w(Role::Page, "DevTools").at(tools),
        w(Role::Text, "<td>secret balance</td>").at(tools),
        does(w(Role::Area, "Console prompt").at(tools), "typed"),
    ];
    let desk = desk(Kind::Browser, widgets, full(vec![never(None, Some(site("bank.example.org")))]));
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(!out.text.contains("secret"), "{}", out.text);
}

/// A button's name with two spaces in it, or one that doesn't break, looks like the name in the rule.
#[test]
fn a_closed_button_stays_closed_however_its_name_is_spaced() {
    let mut wrong = Vec::new();
    for label in [
        "Zorp now",
        "ZORP NOW",
        " Zorp now ",
        "Zorp\u{a0}now",
        "Zorp\u{200b} now",
        "Zorp  now",
        "Zorp\nnow",
        "Zorp now…",
        "Ｚorp now",
    ] {
        let rule =
            Rule { control: Some("Zorp now".into()), ..never(None, Some(Where::App("test.app".into()))) };
        let desk = desk(Kind::Ordinary, vec![does(w(Role::Button, label), "zorp")], full(vec![rule]));
        let id = json!([{"do": "click", "target": "e1"}]);
        desk.look("App");
        let out = desk.act("App", &id);
        if ran(&desk) || !out.text.contains("REFUSED") {
            wrong.push(format!("{label:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A list that is open when the leave to be in the app runs out: closing it needs a question, and before a question the
/// list is closed. That goes round until the whole server is gone, so it is tried in a process of its own.
#[test]
fn a_list_that_is_open_when_a_rule_ends_does_not_end_the_server() {
    let mut ended = Vec::new();
    for inner in ["nevers::inner_a_rule_that_counts_once", "nevers::inner_a_rule_with_an_end"] {
        let this = std::env::current_exe().unwrap();
        let out = std::process::Command::new(this).args(["--exact", inner, "--ignored"]).output().unwrap();
        if !out.status.success() {
            ended.push(format!("{inner}: {} {}", out.status, String::from_utf8_lossy(&out.stderr)));
        }
    }
    assert!(ended.is_empty(), "{ended:#?}");
}

fn chooses(rule: Rule, late: u64) -> usize {
    let caller = Caller {
        kept: vec![Rule { place: Some(Where::App("test.app".into())), ..rule }],
        ..Caller::default()
    };
    let desk = desk(Kind::Ordinary, vec![w(Role::Popup, "Sort by").offers(&["Name", "Date"])], caller);
    desk.fake.world().apps[0].lag = late;
    let person = Says::new(Said::Once);
    let out = act(&desk, &person, &json!([{"do": "choose", "target": "Sort by", "text": "Date"}]));
    assert!(
        !desk.engine.look(&desk.call(), Some("App"), None, None).text.contains("option \"Name\""),
        "{}",
        out.text
    );
    person.asked().len()
}

/// Showing the list, choosing and closing it are one step, and a rule that counts once covers it. The next isn't.
#[test]
fn a_rule_that_counts_once_covers_one_step_with_its_parts() {
    let choose = |text: &str| json!({"do": "choose", "target": "Sort by", "text": text});
    let rule = Rule { times: Some(1), ..allows("once", None, Where::App("test.app".into())) };
    for (steps, asks, used) in
        [(json!([choose("Date")]), 0, 1), (json!([choose("Date"), choose("Name")]), 1, 1)]
    {
        let caller = Caller { kept: vec![rule.clone()], ..Caller::default() };
        let desk = desk(Kind::Ordinary, vec![w(Role::Popup, "Sort by").offers(&["Name", "Date"])], caller);
        let person = Says::new(Said::Once);
        let out = act(&desk, &person, &steps);
        assert_eq!(person.asked().len(), asks, "{}", out.text);
        assert_eq!(out.used.get("once"), Some(&used), "{:?}", out.used);
    }
}

#[test]
#[ignore = "run by the test above"]
fn inner_a_rule_that_counts_once() {
    assert_eq!(chooses(Rule { times: Some(1), ..allows("once", None, Where::AnyApp) }, 20), 0);
}

#[test]
#[ignore = "run by the test above"]
fn inner_a_rule_with_an_end() {
    // It ends before, at any moment of the step, or after it.
    let asked = (0..1300)
        .step_by(10)
        .map(|late| chooses(Rule { until: Some(1), ..allows("ends", None, Where::AnyApp) }, late));
    let asked: Vec<usize> = asked.collect();
    assert!(asked.contains(&0) && asked.iter().all(|n| *n <= 1), "{asked:?}");
}

/// "Only in the rules that are kept, never written by hand": as `times`, which is refused in a layer.
#[test]
fn exactly_is_only_for_what_is_kept() {
    let rule =
        json!({"id": "a", "app": "b", "what": "send", "control": "Send", "exactly": "[]", "answer": "allow"});
    let said = json!({"layers": [{"who": "machine", "name": "a", "level": "ask", "rules": [rule]}]});
    assert!(Caller::read(&said).is_err());
}
