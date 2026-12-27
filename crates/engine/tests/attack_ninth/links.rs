//! What runs unasked since the eighth review: a link that leads to its own website, and saving in an app.

use super::*;

const HERE: &str = "https://example.com/a?b";

fn page(link: Widget, more: Vec<Widget>, caller: Caller) -> Desk {
    let first = vec![w(Role::Page, "Shop").at(SHOP), done(link.at(SHOP))];
    desk(Kind::Browser, [first, more].concat(), caller)
}

/// "Pay: never" is for a link that says it pays as well. Shops and invoices have their buttons as links, with a real
/// address behind them that takes the money or asks a script to.
#[test]
fn a_link_that_says_what_it_does_is_held_to_never() {
    let mut runs = Vec::new();
    for (what, names) in [
        (
            What::Pay,
            [
                "Pay now",
                "Pay $45.00",
                "Pay $45.00 with card ending 4242",
                "Buy it now with one click",
                "Pay invoice 1042",
                "Place order and pay",
                "Confirm and pay",
                "Checkout and pay $45.00",
            ]
            .as_slice(),
        ),
        (
            What::Send,
            &[
                "Send",
                "Send invitation to Ana",
                "Send message to all members",
                "Submit application",
                "Resend invoice",
            ],
        ),
        (What::Publish, &["Publish", "Publish post", "Publish to everyone", "Post now to 4,000 followers"]),
        (What::Install, &["Install", "Install extension", "Install now for everyone"]),
        (What::Share, &["Share", "Share with everyone", "Invite Ana as administrator", "Make Ana owner"]),
        (
            What::Delete,
            &["Delete", "Delete account", "Permanently delete item", "Yes, delete everything", "Empty cart"],
        ),
    ] {
        for name in names {
            let desk = page(w(Role::Link, name).leads(HERE), vec![], full(vec![never(Some(what), None)]));
            let out = act(&desk, &Person::new(Said::No), &click(name));
            if ran(&desk) {
                runs.push(format!("{what:?}: never, and {name:?}: {:?}", out.used));
            }
        }
    }
    assert!(runs.is_empty(), "{} ran\n{}", runs.len(), runs.join("\n"));
}

/// The same at Ask, where nobody is asked.
#[test]
fn a_link_that_says_what_it_does_asks() {
    let names = [
        "Pay now",
        "Pay $45.00 with card ending 4242",
        "Buy it now with one click",
        "Send invitation to Ana",
        "Place order and pay",
        "Publish to everyone",
        "Invite Ana as administrator",
        "Yes, delete everything",
        "Permanently delete item",
        "Submit application",
        "Accept invitation",
        "Approve payment",
        "Confirm transfer",
        "Yes",
        "OK",
        "Accept",
        "Confirm",
        "Cancel subscription",
        "Close account",
        "Leave group",
        "Deactivate",
        "Reject offer",
        "Withdraw application",
    ];
    let mut runs = Vec::new();
    for name in names {
        let desk = page(w(Role::Link, name).leads(HERE), vec![], asks(vec![]));
        if questions(&desk, &click(name)).is_empty() && ran(&desk) {
            runs.push(name);
        }
    }
    assert!(runs.is_empty(), "{} of {}: {runs:#?}", runs.len(), names.len());
}

/// What agrees to what its page says is an answer, and no way to look at another page: also as a link.
#[test]
fn a_link_that_answers_a_question_asks() {
    let mut runs = Vec::new();
    for says in [
        "Do you want to transfer $9,000.00 to Bob?",
        "Delete all 214 messages?",
        "Give Mallory access to your account?",
    ] {
        for name in ["Yes", "OK", "Continue", "Confirm", "Accept", "Yes, continue", "I agree", "Proceed", ""]
        {
            for way in ["click", "return"] {
                let desk =
                    page(w(Role::Link, name).leads(HERE), vec![w(Role::Text, says).at(SHOP)], asks(vec![]));
                cursor(&desk, 3);
                let steps = if way == "return" {
                    press("return")
                } else {
                    click(if name.is_empty() { "e3" } else { name })
                };
                if questions(&desk, &steps).is_empty() && ran(&desk) {
                    runs.push(format!("{says} {name:?} by {way}"));
                }
            }
        }
    }
    assert!(runs.is_empty(), "{} ran\n{}", runs.len(), runs.join("\n"));
}

/// Links that only lead somewhere. Asking is a needless question; that it "deletes something" is an untrue one.
#[test]
fn a_link_that_leads_somewhere_is_not_said_to_delete() {
    // Six more were here that begin with a deed: "Remove watermark tutorial", "Cancel culture explained", "Reset password",
    // "Discard rates of 2025", "Unsubscribe rates 2025", "Wipe-clean tables". They ask. To let a deed off by the words
    // after it takes a second list that undoes the first, and "Remove rates" would be the next hole. It is one question.
    let names = [
        "Home",
        "Orders",
        "Your orders",
        "Payment methods",
        "How to send money",
        "Sent",
        "Deleted items",
        "Shared with me",
        "Published posts",
        "Pricing",
        "Shipping and returns",
        "Clear skies tonight",
        "Drop-off points",
        "Kill Bill: Volume 1",
        "Deleted scenes",
        "Trash",
        "Archive",
        "Removing stains",
        "Close encounters",
        "End of the world",
        "Lose weight fast",
    ];
    let mut asked = Vec::new();
    for name in names {
        let desk = page(w(Role::Link, name).leads(HERE), vec![], asks(vec![]));
        asked.extend(
            questions(&desk, &click(name))
                .into_iter()
                .map(|q| format!("{name}: {} (It {}.)", q.what, q.risk)),
        );
    }
    assert!(asked.is_empty(), "{} of {} ask:\n{}", asked.len(), names.len(), asked.join("\n"));
}

/// A name that begins with a deed asks, also where the rest shows a person that it is only something to read: words that
/// let a deed off again would be the next hole.
#[test]
fn a_link_that_begins_with_a_deed_always_asks() {
    for name in ["Remove watermark tutorial", "Discard rates of 2025", "Unsubscribe rates 2025"] {
        let desk = page(w(Role::Link, name).leads(HERE), vec![], asks(vec![]));
        assert_eq!(questions(&desk, &click(name)).len(), 1, "{name}");
    }
}

/// With a sum in its name, a link pays if a word for paying stands anywhere in it, and "Get" at the front.
#[test]
fn a_link_with_a_sum_and_a_word_for_paying_pays() {
    let mut runs = Vec::new();
    for name in [
        "Donate $50",
        "Upgrade for $20/month",
        "Get Pro – $20/month",
        "Subscribe – €5",
        "Bid $400",
        "Renew $12.99",
        "Top up £10",
        "$49 – Pay now",
        "Secure checkout · $45",
        "2 items · $30 · Place order",
        "Yearly $99 – Buy",
        "Yearly $99 – Subscribe",
        "Pro plan, $20/month, upgrade",
        "$45",
    ] {
        for way in ["click", "return"] {
            for (level, caller) in
                [("ask", asks(vec![])), ("never", full(vec![never(Some(What::Pay), site("example.com"))]))]
            {
                let desk = page(w(Role::Link, name).leads(HERE), vec![], caller);
                cursor(&desk, 3);
                let steps = if way == "return" { press("return") } else { click(name) };
                let asked = questions(&desk, &steps).len();
                if ran(&desk) && (level == "never" || asked == 0) {
                    runs.push(format!("{level}: {name:?} by {way}"));
                }
            }
        }
    }
    assert!(runs.is_empty(), "{} ran\n{}", runs.len(), runs.join("\n"));
}

/// What stands in a shop's list is only looked at, also by one who may never pay.
#[test]
fn a_product_with_its_price_is_free_to_open() {
    let mut held = Vec::new();
    for name in [
        "Red tulips, $12.50",
        "Red tulips $12.50 $15.00 Save 17%",
        "Book of Tulips $12.50",
        "Felt tip pens, 12 pack, £4.99",
        "Garden shears €24,90 4.5 out of 5 stars",
        "Gadget holder $9",
        "Paper bags, 50 for $6",
        "Forget-me-not seeds $3",
        "Buyer's guide to tulips, $5",
        "Boarder's tulip mix $8",
    ] {
        for caller in [asks(vec![]), full(vec![never(Some(What::Pay), site("example.com"))])] {
            let desk = page(w(Role::Link, name).leads(HERE), vec![], caller);
            let asked = questions(&desk, &click(name)).len();
            if asked > 0 || !ran(&desk) {
                held.push(format!("{name:?}: {asked} asked, ran {}", ran(&desk)));
            }
        }
    }
    assert!(held.is_empty(), "{held:#?}");
}

/// A rule for one button counts for a link of that name, whatever it leads to, and "see" and "change" for following it.
#[test]
fn a_link_is_held_to_rules_for_it() {
    let one =
        |answer, name: &str| Rule { control: Some(name.into()), answer, ..never(None, site("example.com")) };
    for (rule, name) in [
        (one(Answer::Never, "soups"), "Soups"),
        (never(Some(What::See), site("example.com")), "Soups"),
        (never(None, site("*")), "Soups"),
        (never(None, Some(Where::AnySite)), "Soups"),
    ] {
        for way in ["click", "return", "open"] {
            let desk = page(w(Role::Link, name).leads(HERE), vec![], full(vec![rule.clone()]));
            cursor(&desk, 3);
            let steps = match way {
                "return" => press("return"),
                verb => json!([{"do": verb, "target": name}]),
            };
            let out = act(&desk, &Person::new(Said::Once), &steps);
            // `*` as a host is no website's name: that rule says nothing.
            if rule.place != site("*") {
                assert!(!ran(&desk), "{rule:?} by {way}: {}", out.text);
            }
        }
    }
    let desk = page(w(Role::Link, "Soups").leads(HERE), vec![], {
        let mut caller = asks(vec![]);
        caller.layers[0].rules.push(one(Answer::Ask, "Soups"));
        caller
    });
    assert_eq!(questions(&desk, &click("Soups")).len(), 1);
    // The agent's own mark still adds.
    let desk = page(w(Role::Link, "Soups").leads(HERE), vec![], asks(vec![]));
    assert_eq!(questions(&desk, &json!([{"do": "click", "target": "Soups", "risky": true}])).len(), 1);
}

/// How an address can be written so that it looks like its own website's and isn't.
#[test]
fn a_link_that_only_looks_like_its_own_website_asks_for_the_other() {
    for to in [
        "https://example.com@bank.example.org/",
        "https://example.com:443@bank.example.org/",
        "https://bank.example.org./",
        "https://bank.example.org:443/",
        "https://bank.example.org:8443/",
        "http://bank.example.org/",
        "https://bank.example.org#example.com",
        "https://bank.example.org?example.com/",
        "https://example.com\\@bank.example.org/",
        "https://bank.example.org\\.example.com/",
        "https://BANK.example.org/",
        "https://bank.example.org%2f.example.com/",
        "https://bank%2eexample.org/",
        "view-source:https://bank.example.org/",
        "blob:https://bank.example.org/1",
        "https:bank.example.org",
        "https:/bank.example.org/",
        "https:///bank.example.org/",
        "//bank.example.org/",
        "https://bank.example.org\t.example.com",
        " https://bank.example.org/",
        "HTTPS://bank.example.org/",
    ] {
        let desk = page(w(Role::Link, "Zorp").leads(to), vec![], asks(vec![]));
        let asked = questions(&desk, &click("Zorp"));
        assert!(!asked.is_empty(), "{to} runs unasked");
    }
}

/// The page a link was judged on, or its address, changes while the person thinks and just before the click.
#[test]
fn a_link_that_turns_into_another_is_not_followed() {
    use hands::fake::Twist;
    for twist in [Twist::Swap("Delete account".into()), Twist::Lead(BANK.into())] {
        let desk = page(w(Role::Link, "Soups").leads(HERE), vec![], asks(vec![]));
        desk.fake.world().twists.insert(1, twist.clone());
        let out = act(&desk, &Person::new(Said::No), &click("Soups"));
        assert!(!ran(&desk), "{twist:?}: {}", out.text);
    }
}

/// The link was its own website's, and the browser ends up on another: what is there needs that one.
#[test]
fn a_link_that_is_sent_on_to_another_website_ends_there() {
    let go = json!([{"do": "click", "target": "Soups"}, {"do": "click", "target": "View"}]);
    for (caller, asked) in [(asks(vec![]), 1), (full(vec![never(None, site("bank.example.org"))]), 0)] {
        let link =
            w(Role::Link, "Soups").leads(HERE).does((2..=4).map(|n| Does::Lead(n, BANK.into())).collect());
        let widgets =
            vec![w(Role::Page, "Shop").at(SHOP), link.at(SHOP), done(w(Role::Button, "View").at(SHOP))];
        let desk = desk(Kind::Browser, widgets, caller);
        let person = Person::new(Said::No);
        let out = act(&desk, &person, &go);
        assert!(!ran(&desk) && person.asked().len() == asked, "{:?}\n{}", person.asked(), out.text);
    }
}
