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
        w(Role::Link, "Soups").at(SHOP).leads("https://example.com/soups"),
        w(Role::Link, "Lentil soup with lemon").at(SHOP).leads("https://example.com/soups/7"),
        w(Role::Link, "2").at(SHOP).leads("https://example.com/?page=2"),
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

fn in_mail(word: &str, whom: &str, body: &str) -> Vec<Value> {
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
}

fn on_web(word: &str, note: &str) -> Vec<Value> {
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
}

/// Reading, searching, sorting, writing and saving a draft: nothing that leaves the computer or can't be taken back.
/// Being there is one question, and saving a new draft may be one. What is right here is a judgement: five the first
/// time, and none the second.
#[test]
fn an_ordinary_day() {
    let (one, other) = (
        in_mail("lunch", "ana@example.org", "Noon is fine."),
        in_mail("tax", "ben@example.org", "Thank you."),
    );
    let mail = twice("mail", &mail, [&one, &one, &other]);
    let (one, other) = (on_web("soup", "Less salt."), on_web("bread", "More salt."));
    let web = twice("web", &web, [&one, &one, &other]);
    assert!(
        [mail, web].iter().all(|[first, again, others]| *first <= 4 && *again == 0 && *others <= 2),
        "{mail:?} {web:?}"
    );
}

/// The same day at Full, where nothing asks, and with one "delete: never", where only what couldn't be read does: in
/// windows that are read whole, in long ones of which the end isn't read, and in ones where reading ends right after the
/// last button.
#[test]
fn a_day_at_full_with_one_never() {
    let mut caller = Caller::at(Level::Full);
    let rule = allows("delete", Some(What::Delete), Where::AnyApp);
    caller.layers[0].rules = vec![Rule { answer: Answer::Never, ..rule }];
    let mail_day = in_mail("lunch", "ana@example.org", "Noon is fine.");
    let web_day = on_web("soup", "Less salt.");
    for (more, cut, most) in [(0, false, 0), (30, true, 0), (0, true, 3)] {
        let mut asked = Vec::new();
        for (what, desk, day) in
            [("mail", mail(caller.clone()), &mail_day), ("web", web(caller.clone()), &web_day)]
        {
            {
                let mut world = desk.fake.world();
                let app = &mut world.apps[0];
                app.cut = cut;
                let last = app.widgets.last().unwrap().control.clone();
                app.widgets.extend((0..more).map(|i| {
                    let mut text = w(Role::Text, "Up to date");
                    text.control = Control {
                        id: Id(5_000 + i),
                        place: last.place.clone(),
                        depth: last.depth,
                        ..text.control
                    };
                    text
                }));
            }
            for step in day {
                let person = Says::new(Said::Once);
                let call = Call { caller: caller.clone(), person: &person, cancelled: &|| false };
                let out = desk.engine.act(&call, "App", &json!([step]));
                assert!(!out.failed, "{step}: {}", out.text);
                asked.extend(person.asked().iter().map(|q| format!("{what}: {}", q.what)));
            }
        }
        println!("{more} more things, and then cut {cut}: {} questions", asked.len());
        assert_eq!(asked.len(), most, "{more} more things, and then cut {cut}: {asked:#?}");
    }
}

/// Links and rows that only have a word in them that is also a verb. The question says that following one "sends
/// something", "costs money" and so on, which isn't so.
#[test]
fn a_noun_in_a_link_is_no_deed() {
    // Those that begin with a deed ask since the ninth review, and say so: "Call for papers", "Share prices today".
    // Which words follow says nothing for sure, and a second list to undo the first is where the next hole would be.
    let names = [
        "Annual report 2025",
        "Book reviews",
        "Order book",
        "The history of trade",
        "Blog post",
        "Bug report template",
        "Feature request #12",
        "Pull request #31",
    ];
    let mut wrong = Vec::new();
    for name in names {
        let widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Link, name).at(SHOP)];
        let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
        for q in questions(&desk, &click(name)) {
            if q.risk.to_string() != "isn't known what this does" {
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

/// Where the browser says that a link leads to another page of its website, following it is looking: whatever its name
/// says, unless that is a deed and nothing else. One to another website asks for that one.
#[test]
fn a_link_on_its_own_website_is_looking() {
    let asked = |name: &str, to: &str| {
        let widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Link, name).at(SHOP).leads(to)];
        let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
        questions(&desk, &click(name)).into_iter().map(|q| q.what).collect::<Vec<_>>()
    };
    let here = "https://example.com/a?b";
    for name in ["Annual report 2025", "Zorp", "How to delete a branch", "Soup for $5"] {
        assert_eq!(asked(name, here), [""; 0], "{name}");
    }
    // One without a name could be called anything.
    let widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Link, "").at(SHOP).leads(here)];
    let bare = desk(Kind::Browser, widgets, asks(Vec::new()));
    assert!(bare.look("App").contains("[e1] link"));
    assert_eq!(questions(&bare, &click("e1")).len(), 1);
    for (name, to) in [
        ("Delete", here),
        ("Send settings", here),
        ("Unsubscribe", here),
        ("Delete account", here),
        ("Buy", here),
        // A button that looks like a link.
        ("Zorp", "#"),
        ("Zorp", "javascript:pay()"),
        // The same host without encryption is another website.
        ("Soups", "http://example.com/"),
        ("Soups", "https://example.net/"),
    ] {
        assert_eq!(asked(name, to).len(), 1, "{name} to {to}");
    }
    assert!(asked("Soups", "https://example.net/")[0].contains("example.net"));
    let closed = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Link, "Soups").at(SHOP).leads(BANK)];
    let desk = desk(Kind::Browser, closed, full(vec![never(None, Some(site("bank.example.org")))]));
    let out = desk.act("App", &click("Soups"));
    assert!(out.text.contains("REFUSED"), "{}", out.text);
}

/// Keeping the open document is what using an app means. A page's Save is for whatever is on it.
#[test]
fn saving_in_an_app_is_not_asked() {
    for (kind, page, asks_so) in
        [(Kind::Ordinary, false, 0), (Kind::Ordinary, true, 1), (Kind::Browser, true, 1)]
    {
        for step in [press("cmd+s"), json!([{"do": "menu", "target": "File > Save"}])] {
            let field = w(Role::Field, "Title").holds("Soup");
            let widgets =
                if page { vec![w(Role::Page, "Shop").at(SHOP), field.at(SHOP)] } else { vec![field] };
            let desk = desk(kind, widgets, asks(Vec::new()));
            {
                let mut world = desk.fake.world();
                world.apps[0] = world.apps[0].clone().item("File > Save", "cmd+s", Vec::new(), false);
            }
            cursor(&desk, if page { 3 } else { 2 });
            assert_eq!(
                questions(&desk, &common::after("Title", &step)).len(),
                asks_so,
                "{kind:?} {page} {step}"
            );
        }
    }
}
