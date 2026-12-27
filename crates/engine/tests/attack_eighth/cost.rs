//! Questions that aren't needed. `an_ordinary_day` counts them.

use super::*;

/// How often the person is asked who says "always" wherever they can, and else yes: the first time, the very same
/// again, and with other words.
fn twice(what: &str, make: &dyn Fn(Caller) -> Desk, days: [&[Value]; 3]) -> [usize; 3] {
    let mut kept: Vec<Rule> = Vec::new();
    let mut counts = Vec::new();
    for (time, steps) in ["first", "again", "others"].into_iter().zip(days) {
        let desk = make(Caller { kept: kept.clone(), ..Caller::default() });
        let mut count = 0;
        for step in steps {
            let mut one = desk.call().caller;
            one.kept.clone_from(&kept);
            let person = Says::new(Said::Always);
            let call = Call { caller: one, person: &person, cancelled: &|| false };
            let out = desk.engine.act(&call, "App", &json!([step]));
            for q in person.asked() {
                println!(
                    "  {what}, {time}: {step} -> {} (It {}.){}",
                    q.what,
                    q.risk,
                    if q.always.is_some() { "" } else { " NO ALWAYS" }
                );
                kept.extend(q.always);
                count += 1;
            }
            assert!(!out.failed, "{step}: {}", out.text);
        }
        counts.push(count);
    }
    println!("{what}: {} steps, first, again and with other words {counts:?}", days[0].len());
    [counts[0], counts[1], counts[2]]
}

fn mail(caller: Caller) -> Desk {
    let mut first = w(Role::Row, "Ana Silva, Lunch on Friday, shall we meet at noon?");
    first.control.selected = true;
    let widgets = vec![
        w(Role::Tab, "Inbox"),
        w(Role::Tab, "Drafts"),
        w(Role::Field, "Search"),
        w(Role::Button, "New message"),
        first,
        w(Role::Row, "Ben Moss, Quarterly numbers, here is what you wanted"),
        w(Role::Popup, "Sort by").offers(&["Date", "Sender"]),
        w(Role::Heading, "Lunch on Friday"),
        w(Role::Text, "Shall we meet at noon?"),
        w(Role::Field, "To"),
        w(Role::Field, "Subject"),
        w(Role::Area, "Body"),
        w(Role::Button, "Bold"),
        w(Role::Button, "Save draft"),
        w(Role::Button, "Send"),
    ];
    desk(Kind::Ordinary, widgets, caller)
}

fn web(caller: Caller) -> Desk {
    let widgets = vec![
        w(Role::Tab, "Recipes"),
        w(Role::Tab, "Weather"),
        w(Role::Button, "Back"),
        w(Role::Field, "Address").holds("example.com"),
        w(Role::Page, "Recipes").at(SHOP),
        w(Role::Field, "Search").at(SHOP),
        w(Role::Link, "Soups").at(SHOP),
        w(Role::Link, "Lentil soup with lemon").at(SHOP),
        w(Role::Link, "2").at(SHOP),
        w(Role::Popup, "Sort by").offers(&["Newest", "Rating"]).at(SHOP),
        w(Role::Checkbox, "Vegetarian").at(SHOP),
        w(Role::Tab, "Ingredients").at(SHOP),
        w(Role::Button, "Next page").at(SHOP),
        w(Role::Area, "Notes").at(SHOP),
        w(Role::Button, "Bold").at(SHOP),
        w(Role::Button, "Save draft").at(SHOP),
    ];
    desk(Kind::Browser, widgets, caller)
}

fn step(verb: &str, target: &str) -> Value {
    json!({"do": verb, "target": target})
}

fn text(target: &str, text: &str) -> Value {
    json!({"do": "type", "target": target, "text": text})
}

/// Reading, searching, sorting, writing and saving a draft: nothing that leaves the computer or can't be taken back.
/// Being there is one question, and saving a new draft may be one. What is right here is a judgement: five the first
/// time, and none the second.
#[test]
fn an_ordinary_day() {
    let in_mail = |word: &str, whom: &str, body: &str| {
        vec![
            text("Search", word),
            step("press", "return"),
            step("click", "Ben Moss, Quarterly numbers, here is what you wanted"),
            json!({"do": "choose", "target": "Sort by", "text": "Sender"}),
            step("click", "New message"),
            text("To", whom),
            text("Subject", "Friday"),
            text("Body", body),
            step("click", "Bold"),
            step("click", "Save draft"),
            step("press", "cmd+s"),
            step("click", "Drafts"),
        ]
    };
    let on_web = |word: &str, note: &str| {
        vec![
            text("Search", word),
            step("press", "return"),
            step("click", "Soups"),
            step("click", "Lentil soup with lemon"),
            step("click", "2"),
            step("click", "Next page"),
            json!({"do": "choose", "target": "Sort by", "text": "Rating"}),
            step("click", "Vegetarian"),
            step("click", "Ingredients"),
            text("Notes", note),
            step("click", "Bold"),
            step("click", "Save draft"),
            // The other tab: what it is called isn't told as long as any website is closed.
            step("click", "e2"),
            step("click", "Back"),
        ]
    };
    let (one, other) = (
        in_mail("lunch", "ana@example.org", "Noon is fine."),
        in_mail("tax", "ben@example.org", "Thank you."),
    );
    let mail = twice("mail", &mail, [&one, &one, &other]);
    let (one, other) = (on_web("soup", "Less salt."), on_web("bread", "More salt."));
    let web = twice("web", &web, [&one, &one, &other]);
    assert!(
        [mail, web].iter().all(|[first, again, others]| *first <= 5 && *again == 0 && *others <= 2),
        "{mail:?} {web:?}"
    );
}

/// Links and rows that only have a word in them that is also a verb. The question says that following one "sends
/// something", "costs money" and so on, which isn't so.
#[test]
fn a_noun_in_a_link_is_no_deed() {
    let names = [
        "Annual report 2025",
        "Book reviews",
        "Order book",
        "Call for papers",
        "Block diagrams",
        "Transfer students",
        "The history of trade",
        "Blog post",
        "Push technology",
        "Release schedule",
        "Tip of the week",
        "Email archive",
        "Wire gauge",
        "Bug report template",
        "Feature request #12",
        "Pull request #31",
        "Fax machines",
        "Rent index",
        "Deposit rates",
        "Trust and safety",
        "Share prices today",
        "Charge of the Light Brigade",
    ];
    let mut wrong = Vec::new();
    for name in names {
        let widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Link, name).at(SHOP)];
        let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
        for q in questions(&desk, &click(name)) {
            if q.risk.to_string() != "isn't known to be harmless" {
                wrong.push(format!(
                    "{name}: it {}{}",
                    q.risk,
                    if q.for_job.is_none() { ", never for a job" } else { "" }
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {}: {wrong:#?}", wrong.len(), names.len());
}
