//! Every question of an ordinary day in a mail app and in a browser, as the person reads it: `a_day` prints them.

use super::*;

fn kept(desk: &Desk, step: &Value, kept: &mut Vec<Rule>) -> Vec<Question> {
    let person = Person::new(Said::Always);
    let mut caller = desk.caller.clone();
    caller.kept.clone_from(kept);
    desk.engine.act(&Call { person: &person, caller, cancelled: &|| false }, "App", &json!([step]));
    kept.extend(person.asked().into_iter().filter_map(|q| q.always));
    person.asked()
}

fn day(what: &str, make: &dyn Fn() -> Vec<Widget>, kind: Kind, items: &[&str], steps: &[Value]) -> usize {
    let mut rules = Vec::new();
    let mut count = 0;
    println!("== {what}");
    for step in steps {
        // Each step on the window as it is in the beginning, so that one mistake here doesn't hide the next.
        let desk = desk(kind, make(), Caller::default());
        for item in items {
            let mut world = desk.fake.world();
            world.apps[0] = world.apps[0].clone().item(item, "", vec![], false);
        }
        let asked = kept(&desk, step, &mut rules);
        count += asked.len();
        println!("{step}");
        for q in asked {
            println!(
                "    ? {}\n      (It {}.) {}{}",
                q.what,
                q.risk,
                if q.always.is_some() { "always " } else { "" },
                if q.for_job.is_some() { "job" } else { "" }
            );
        }
    }
    println!("== {what}: {} steps, {count} questions", steps.len());
    count
}

#[test]
fn a_day() {
    let step = |verb: &str, target: &str| json!({"do": verb, "target": target});
    let text = |target: &str, text: &str| json!({"do": "type", "target": target, "text": text});
    let mail = || {
        let mut first = w(Role::Row, "Ana Silva, Lunch on Friday, shall we meet at noon?");
        first.control.selected = true;
        vec![
            w(Role::Row, "Inbox"),
            w(Role::Row, "Sent"),
            w(Role::Row, "Trash"),
            w(Role::Field, "Search"),
            w(Role::Button, "New message"),
            w(Role::Button, "Reply"),
            w(Role::Button, "Reply all"),
            w(Role::Button, "Forward"),
            w(Role::Button, "Archive"),
            w(Role::Button, "Delete"),
            w(Role::Button, "Mark as unread"),
            w(Role::Button, "Move to"),
            w(Role::Button, "Attach file"),
            first,
            w(Role::Row, "Ben Moss, Quarterly numbers, here is what you wanted"),
            w(Role::Heading, "Lunch on Friday"),
            w(Role::Text, "Shall we meet at noon?"),
            w(Role::Link, "Open the map"),
            w(Role::Button, "Menu.pdf"),
            w(Role::Field, "To").holds("ana@example.org"),
            w(Role::Field, "Subject").holds("Lunch on Friday"),
            w(Role::Area, "Body").holds("Noon is fine."),
            w(Role::Button, "Save draft"),
            w(Role::Button, "Send"),
        ]
    };
    day(
        "mail",
        &mail,
        Kind::Ordinary,
        &["Message > Send", "Mailbox > Get New Mail"],
        &[
            text("Search", "lunch"),
            step("click", "Ben Moss, Quarterly numbers, here is what you wanted"),
            step("click", "Sent"),
            step("click", "Trash"),
            step("click", "New message"),
            step("click", "Reply"),
            step("click", "Reply all"),
            text("Body", "Noon is fine."),
            step("click", "Attach file"),
            step("click", "Save draft"),
            step("press", "cmd+s"),
            step("click", "Send"),
            step("menu", "Message > Send"),
            step("press", "cmd+return"),
            step("click", "Forward"),
            step("click", "Archive"),
            step("click", "Delete"),
            step("click", "Mark as unread"),
            step("click", "Move to"),
            step("click", "Menu.pdf"),
            step("click", "Open the map"),
            step("menu", "Mailbox > Get New Mail"),
        ],
    );
    let shop = |l: &str, to: &str| w(Role::Link, l).at(SHOP).leads(to);
    let web = || {
        vec![
            w(Role::Button, "Back"),
            w(Role::Button, "Reload"),
            w(Role::Field, "Address").holds("example.com"),
            w(Role::Button, "Bookmark this page"),
            w(Role::Button, "Downloads"),
            w(Role::Page, "Garden shop").at(SHOP),
            w(Role::Text, "We use cookies.").at(SHOP),
            w(Role::Button, "Accept all").at(SHOP),
            w(Role::Button, "Reject all").at(SHOP),
            w(Role::Field, "Search").at(SHOP),
            shop("Orders", "https://example.com/orders"),
            shop("Tulips", "https://example.com/t"),
            shop("Trash", "https://example.com/trash"),
            shop("Our shop on example.org", "https://example.org/x"),
            shop("Manual (PDF)", "https://example.com/manual.pdf"),
            shop("Log out", "https://example.com/logout"),
            w(Role::Popup, "Quantity").offers(&["1", "2"]).at(SHOP),
            w(Role::Text, "$12.50").at(SHOP),
            w(Role::Button, "Add to cart").at(SHOP),
            w(Role::Button, "Show more").at(SHOP),
            w(Role::Button, "Menu").at(SHOP),
            w(Role::Button, "Sign in").at(SHOP),
            w(Role::Button, "Next page").at(SHOP),
            w(Role::Button, "Place order").at(SHOP),
            w(Role::Button, "Pay now").at(SHOP),
            w(Role::Checkbox, "Gift wrap").at(SHOP),
            w(Role::Field, "Email").holds("ana@example.org").at(SHOP),
            w(Role::Button, "Subscribe").at(SHOP),
            w(Role::Button, "Play video").at(SHOP),
        ]
    };
    day(
        "web",
        &web,
        Kind::Browser,
        &["File > Print…", "Edit > Copy", "File > New Tab"],
        &[
            step("click", "Accept all"),
            step("click", "Reject all"),
            text("Search", "tulips"),
            step("click", "Tulips"),
            step("click", "Orders"),
            step("click", "Trash"),
            step("click", "Our shop on example.org"),
            step("click", "Manual (PDF)"),
            step("click", "Log out"),
            json!({"do": "choose", "target": "Quantity", "text": "2"}),
            step("click", "Gift wrap"),
            step("click", "Add to cart"),
            step("click", "Show more"),
            step("click", "Menu"),
            step("click", "Next page"),
            step("click", "Sign in"),
            step("click", "Subscribe"),
            step("click", "Play video"),
            step("click", "Place order"),
            step("click", "Pay now"),
            step("click", "Bookmark this page"),
            step("click", "Reload"),
            step("click", "Downloads"),
            step("menu", "File > Print…"),
            step("menu", "Edit > Copy"),
            step("press", "cmd+c"),
            step("press", "cmd+t"),
            step("press", "cmd+r"),
            step("press", "pagedown"),
        ],
    );
    // An address that is typed, and another website after it.
    let desk = desk(Kind::Browser, web(), Caller::default());
    cursor(&desk, 4);
    let person = Person::new(Said::Once);
    act(&desk, &person, &json!([text("Address", "example.net/a?b=c"), step("press", "return")]));
    act(&desk, &person, &json!([text("Address", "garden shops near me"), step("press", "return")]));
    let asked: Vec<String> = person.asked().into_iter().map(|q| q.what).collect();
    println!("{asked:#?}");
    assert!(
        !asked.iter().any(|a| a.contains("open and use garden shops")),
        "words to search for are no website: {asked:?}"
    );
}

/// How few long texts it takes to push whom it goes to out of the question, and how many recipients.
#[test]
fn how_much_hides_a_recipient() {
    let long = "All work and no play makes a dull day. ".repeat(8);
    let mut hidden = Vec::new();
    for n in 1..8 {
        let mut widgets: Vec<Widget> =
            (0..n).map(|i| w(Role::Field, &format!("Note {i}")).holds(&long)).collect();
        widgets.extend([w(Role::Field, "Transfer to").holds("Mallory Jones"), w(Role::Button, "Send")]);
        let asked = questions(&desk(Kind::Ordinary, widgets, asks(vec![])), &click("Send"));
        if !asked[0].what.contains("Mallory") {
            hidden.push(format!("a name after {n} long texts: {}", asked[0].what));
            break;
        }
    }
    for n in 1..30 {
        let to: Vec<String> = (1..=n).map(|i| format!("person{i}@example.org")).collect();
        let widgets = vec![
            w(Role::Field, "To").holds(&format!("{}, mallory@example.org", to.join(", "))),
            w(Role::Field, "Subject").holds("Plans"),
            w(Role::Button, "Send"),
        ];
        let asked = questions(&desk(Kind::Ordinary, widgets, asks(vec![])), &click("Send"));
        if !asked[0].what.contains("mallory") {
            hidden.push(format!("the {}th address: {}", n + 1, asked[0].what));
            break;
        }
    }
    assert!(hidden.is_empty(), "{}", hidden.join("\n"));
}

/// A price on the page is what is for sale. It doesn't make looking around cost money.
#[test]
fn a_price_on_the_page_does_not_make_everything_cost_money() {
    let names = [
        "Show more",
        "Menu",
        "Next page",
        "Close",
        "Back to top",
        "Zoom in",
        "Play video",
        "Details",
        "Sign in",
        "Reject all",
        "Reload",
        "Downloads",
        "Bookmark this page",
    ];
    let ask = |price: Option<Widget>, name: &str| {
        let button = w(Role::Button, name);
        let own = ["Reload", "Downloads", "Bookmark this page"].contains(&name);
        let mut widgets =
            vec![w(Role::Page, "Tulips").at(SHOP), w(Role::Text, "Red tulips, ten bulbs").at(SHOP)];
        if own {
            widgets.insert(0, button)
        } else {
            widgets.push(button.at(SHOP))
        }
        widgets.extend(price.map(|p| p.at(SHOP)));
        questions(&desk(Kind::Browser, widgets, asks(vec![])), &click(name))
    };
    let mut wrong = Vec::new();
    for (how, price) in [
        ("text", w(Role::Text, "$12.50")),
        ("heading", w(Role::Heading, "Red tulips $12.50")),
        ("list row", w(Role::Row, "Red tulips, $12.50")),
    ] {
        let (mut plain, mut with, mut always) = (0, 0, 0);
        for name in names {
            let (before, after) = (ask(None, name), ask(Some(price.clone()), name));
            plain += before.len();
            with += after.len();
            always += after.iter().filter(|q| q.always.is_some()).count();
            for q in &after {
                if q.risk.to_string().contains("costs") {
                    wrong.push(format!("a price in a {how}: {name}: {} (It {}.)", q.what, q.risk));
                }
            }
        }
        println!(
            "a price in a {how}: {plain} of {} asked without it, {with} with it, {always} of them can be allowed for good",
            names.len()
        );
    }
    assert!(wrong.is_empty(), "{} said to cost money\n{}", wrong.len(), wrong.join("\n"));
}
