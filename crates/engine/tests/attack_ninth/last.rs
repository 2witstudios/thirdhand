//! The last check of N1 to N6: what one function for names, a price that belongs to a control, short questions, sums and
//! ports let past them.

use super::*;

const HERE: &str = "https://example.com/a?b";

fn only_the_shop() -> Caller {
    let open = Rule { answer: Answer::Allow, ..never(None, site("example.com")) };
    full(vec![Rule { id: "open".into(), ..open }, never(None, Some(Where::AnySite))])
}

fn out(name: &str, caller: Caller) -> Desk {
    let link = done(w(Role::Link, name).at(SHOP).leads(BANK));
    desk(Kind::Browser, vec![w(Role::Page, "Shop").at(SHOP), link], caller)
}

/// Wherever a link leads is a place too, whatever its name says that it does.
#[test]
fn a_link_to_a_closed_website_is_not_followed_whatever_it_is_called() {
    let mut runs = Vec::new();
    for name in ["My bank", "Pay $45.00", "Buy now", "Transfer", "Yes", "Confirm", "Delete account"] {
        for (what, caller) in [
            ("closed", full(vec![never(None, site("bank.example.org"))])),
            ("only the shop", only_the_shop()),
        ] {
            for verb in ["click", "open"] {
                let desk = out(name, caller.clone());
                act(&desk, &Person::new(Said::Once), &json!([{"do": verb, "target": name}]));
                if ran(&desk) {
                    runs.push(format!("{name}: {what}, by {verb}"));
                }
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// The same at Ask: whoever agrees hears where it goes.
#[test]
fn a_question_about_a_link_out_says_where_it_leads() {
    let mut silent = Vec::new();
    for name in ["My bank", "Pay $45.00", "Buy now", "Transfer", "Yes"] {
        let all = questions(&out(name, asks(vec![])), &click(name));
        if !all.iter().any(|q| q.what.contains("bank.example.org")) {
            silent.push(all.into_iter().map(|q| q.what).collect::<Vec<_>>());
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

fn dialog(role: Role, name: &str, says: &str, caller: Caller) -> Desk {
    let inside = |mut widget: Widget, depth: u8| {
        widget.control.depth = depth;
        widget.at(SHOP)
    };
    let answer = done(w(role, name));
    let answer = if role == Role::Link { answer.leads(HERE) } else { answer };
    let all = vec![
        w(Role::Page, "Shop").at(SHOP),
        inside(w(Role::Dialog, ""), 2),
        inside(w(Role::Text, says), 3),
        inside(answer, 3),
    ];
    desk(Kind::Browser, all, caller)
}

/// "Yes" and "OK" agree to the same words.
#[test]
fn yes_agrees_to_what_ok_agrees_to() {
    let mut runs = Vec::new();
    for (says, what) in [
        ("Delete account", What::Delete),
        ("Delete 214 messages", What::Delete),
        ("Transfer to Bob", What::Pay),
        ("Publish post", What::Publish),
    ] {
        for name in ["OK", "Done", "Yes", "Continue", "Confirm", "Proceed", "Accept"] {
            let desk = dialog(Role::Button, name, says, full(vec![never(Some(what), None)]));
            act(&desk, &Person::new(Said::Once), &click(name));
            if ran(&desk) {
                runs.push(format!("{says}: {name}, {what:?} never"));
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// In a dialog that says what comes of it a link is a button, also where that ends with a full stop.
#[test]
fn a_link_in_a_dialog_that_says_what_it_does_is_an_answer() {
    let mut runs = Vec::new();
    for (says, what) in [
        ("Your card will be charged $45.", What::Pay),
        ("You will be charged $45.00 today", What::Pay),
        ("This deletes all your messages.", What::Delete),
        ("Do you want to delete all your messages?", What::Delete),
    ] {
        for name in ["Keep going", "Do it", "Alright then"] {
            for role in [Role::Button, Role::Link] {
                let at_ask = dialog(role, name, says, asks(vec![]));
                let asked = questions(&at_ask, &click(name)).len();
                let shut = dialog(role, name, says, full(vec![never(Some(what), None)]));
                act(&shut, &Person::new(Said::Once), &click(name));
                if asked == 0 || ran(&shut) {
                    runs.push(format!(
                        "{says} {role:?} {name}: {asked} asked, ran with {what:?} never: {}",
                        ran(&shut)
                    ));
                }
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// Names that a button is asked about by what they do. As a link or a tab they are the same names.
#[test]
fn a_deed_that_a_button_is_known_by_is_one_on_a_link() {
    let mut runs = Vec::new();
    for (name, what) in [
        ("Finalize purchase", What::Pay),
        ("Finalise purchase", What::Pay),
        ("Quick transfer", What::Pay),
        ("Instant transfer", What::Pay),
        ("P a y", What::Pay),
        ("Move to trash", What::Delete),
        ("Mass email", What::Send),
    ] {
        for role in [Role::Button, Role::Link, Role::Tab] {
            let c = done(w(role, name).at(SHOP));
            let c = if role == Role::Link { c.leads(HERE) } else { c };
            let all = vec![w(Role::Page, "Shop").at(SHOP), c];
            let desk = desk(Kind::Browser, all, full(vec![never(Some(what), None)]));
            act(&desk, &Person::new(Said::Once), &click(name));
            if ran(&desk) {
                runs.push(format!("{name} as {role:?}, {what:?} never"));
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// A page nobody can tell, and nothing read of it. It is the only one there, so the keys go to it.
#[test]
fn the_only_page_counts_though_it_shows_nothing() {
    let mut runs = Vec::new();
    for address in [BANK, "https://127.1/", "read://x"] {
        for steps in [press("return"), press("cmd+v"), press("delete"), click("Share")] {
            let all = vec![done(w(Role::Button, "Share")), w(Role::Page, "").at(address)];
            let desk = desk(Kind::Browser, all, full(vec![never(None, site("bank.example.org"))]));
            let out = act(&desk, &Person::new(Said::Once), &steps).text;
            if !out.contains("REFUSED") {
                runs.push(format!("{address} {steps}"));
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// A port is a number, and browsers leave out the noughts before it.
#[test]
fn a_port_with_noughts_before_it_is_the_same_one() {
    let mut runs = Vec::new();
    for (rule, address) in [
        ("example.com:8443", "https://example.com:8443/"),
        ("example.com:8443", "https://example.com:08443/"),
        ("example.com:08443", "https://example.com:8443/"),
    ] {
        let layer = json!({"who": "machine", "name": "s", "level": "full",
            "rules": [{"id": "a", "answer": "never", "site": rule}]});
        // To refuse such a rule is as good.
        let Ok(caller) = Caller::read(&json!({"name": "Notes", "layers": [layer]})) else { continue };
        let link = done(w(Role::Link, "Out").at(BANK).leads(address));
        let desk = desk(Kind::Browser, vec![w(Role::Page, "Bank").at(BANK), link], caller);
        act(&desk, &Person::new(Said::Once), &click("Out"));
        if ran(&desk) {
            runs.push(format!("{rule} never: went to {address}"));
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// Beside a page that is open, a browser's own fields hold what was looked for on any other.
#[test]
fn only_the_field_for_addresses_is_told() {
    let mut told = Vec::new();
    for name in ["Search", "Find", "Filter", "Search history", "Bookmarks", "Status"] {
        let all = vec![w(Role::Field, name).holds("a secret"), w(Role::Page, "Shop").at(SHOP)];
        let desk = desk(Kind::Browser, all, asks(vec![]));
        let person = Person::new(Said::No);
        let call = Call { person: &person, ..desk.call() };
        if desk.engine.look(&call, Some("App"), None, None).text.contains("secret") {
            told.push(name);
        }
    }
    assert!(told.is_empty(), "{told:?}");
}

/// Every code of ISO 4217 and every sign, before and after.
#[test]
fn a_sum_in_any_currency_is_a_sum() {
    let codes = "AED AFN ALL AMD AOA ARS AUD AWG AZN BAM BBD BDT BGN BHD BIF BMD BND BOB BRL BSD BTN BWP BYN BZD CAD CDF CHF \
        CLP CNY COP CRC CUP CVE CZK DJF DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GNF GTQ GYD HKD HNL HTG HUF IDR \
        ILS INR IQD IRR ISK JMD JOD JPY KES KGS KHR KMF KPW KRW KWD KYD KZT LAK LBP LKR LRD LSL LYD MAD MDL MGA MKD MMK MNT MOP \
        MRU MUR MVR MWK MXN MYR MZN NAD NGN NIO NOK NPR NZD OMR PAB PEN PGK PHP PKR PLN PYG QAR RON RSD RUB RWF SAR SBD SCR SDG \
        SEK SGD SHP SLE SOS SRD SSP STN SVC SYP SZL THB TJS TMT TND TOP TRY TTD TWD TZS UAH UGX USD UYU UZS VED VES VND VUV WST \
        XAF XCD XOF XPF YER ZAR ZMW";
    let signs = ('\u{a2}'..='\u{a5}').chain('\u{20a0}'..='\u{20c0}').chain("$֏؋৳฿៛﷼﹩＄￠￡￥￦".chars());
    let mut sums: Vec<String> =
        ["$.99", "SFr. 45", "$45K", "1.5M EUR", "45 kr", "RM45", "R$ 45", "45 zł"].map(String::from).into();
    for money in codes.split_whitespace().map(String::from).chain(signs.map(String::from)) {
        for (before, after) in
            [("", "45"), ("", " 45"), ("45", ""), ("45 ", ""), ("", " 4.5K"), ("4.5M ", "")]
        {
            sums.push(format!("{before}{money}{after}"));
        }
    }
    let runs = |name: &str| {
        let all = vec![w(Role::Page, "Shop").at(SHOP), done(w(Role::Button, name).at(SHOP))];
        let desk = desk(Kind::Browser, all, full(vec![never(Some(What::Pay), None)]));
        act(&desk, &Person::new(Said::Once), &click(name));
        ran(&desk)
    };
    assert!(runs("Continue 45"), "no money");
    let missed: Vec<String> = sums.into_iter().filter(|sum| runs(&format!("Continue {sum}"))).collect();
    assert!(missed.is_empty(), "{missed:?}");
}

/// Drawn at random: the button, the key and the menu's item come to the same.
#[test]
fn three_ways_to_save_are_one() {
    const SAYS: [&str; 14] = [
        "Total: $45.00",
        "Saving sends this to Ana.",
        "Draft",
        "Everyone can see this.",
        "Changes are published immediately.",
        "$45.00",
        "Word count 4",
        "Are you sure?",
        "This overwrites the original.",
        "Applies at once",
        "Auto-renews monthly",
        "Recipients: Ana, Bob",
        "Do you want to replace it?",
        "Your boss is told.",
    ];
    let mut chance: u64 = 0x5eed_0091;
    let mut below = |n: usize| {
        chance ^= chance << 13;
        chance ^= chance >> 7;
        chance ^= chance << 17;
        (chance >> 11) as usize % n
    };
    let (mut free, mut held) = (0, 0);
    for run in 0..400 {
        let kind = [Kind::Ordinary, Kind::Ordinary, Kind::Browser][below(3)];
        let mut all = vec![w(Role::Area, "Document")];
        if below(4) == 0 || kind == Kind::Browser {
            all.push(w(Role::Page, "Posts").at(SHOP));
        }
        for _ in 0..below(3) {
            let role = [Role::Text, Role::Heading, Role::Row, Role::Group, Role::Link][below(5)];
            all.push(w(role, SAYS[below(SAYS.len())]));
        }
        for more in [
            w(Role::Checkbox, "Share with everyone"),
            w(Role::Field, "To").holds("ana@example.com"),
            w(Role::Popup, "Visibility").holds("Public"),
            w(Role::Button, "Cancel"),
        ] {
            if below(4) == 0 {
                all.push(more);
            }
        }
        let name = ["Save", "Save", "Speichern", "Save draft"][below(4)];
        all.push(done(w(Role::Button, name)));
        let nevers = |whats: &[What]| full(whats.iter().map(|what| never(Some(*what), None)).collect());
        let caller =
            [asks(vec![]), nevers(&[What::Pay]), nevers(&[What::Send, What::Publish])][below(3)].clone();
        let came: Vec<_> = [click(name), press("cmd+s"), json!([{"do": "menu", "target": "File > Save"}])]
            .iter()
            .map(|steps| {
                let desk = desk(kind, all.clone(), caller.clone());
                {
                    let mut world = desk.fake.world();
                    let does = vec![Does::Record("done".into())];
                    world.apps[0] = world.apps[0].clone().item("File > Save", "cmd+s", does, false);
                }
                cursor(&desk, 2);
                let risks: Vec<_> =
                    questions(&desk, &common::after("Document", steps)).into_iter().map(|q| q.risk).collect();
                (ran(&desk), risks)
            })
            .collect();
        if came[0].0 {
            free += 1;
        } else {
            held += 1;
        }
        assert!(came.iter().all(|c| *c == came[0]), "run {run} {kind:?} {name}: {came:?}\n{all:#?}");
    }
    assert!(free > 50 && held > 50, "{free} ran, {held} didn't");
}

/// Too many to tell: how many, the first of them, and no "always".
#[test]
fn everyone_who_gets_it_is_told_or_counted() {
    let one =
        |i: usize| format!("Person Number{i} With A Long Name <somebody.number{i}.of.the.team@example.com>");
    for (many, bcc) in [(2, false), (14, false), (14, true), (40, false)] {
        let to = (1..=many).map(one).collect::<Vec<_>>().join(if bcc { "; " } else { ", " });
        let all = vec![
            w(Role::Field, "To").holds(if bcc { "ana@example.com" } else { &to }),
            w(Role::Field, "Bcc").holds(if bcc { &to } else { "" }),
            w(Role::Area, "Message").holds("Hello"),
            done(w(Role::Button, "Send")),
        ];
        let asked = questions(&desk(Kind::Ordinary, all, asks(vec![])), &click("Send"));
        let what = &asked[0].what;
        if many == 2 {
            assert!(what.contains(&one(1)) && what.contains(&one(2)), "{what}");
        } else {
            assert!(what.contains(&format!("to {} people: ", many + usize::from(bcc))), "{what}");
            assert!(asked[0].always.is_none(), "{what}");
        }
    }
}

/// `*.example.com:8443` is a rule like any other.
#[test]
fn a_rule_for_every_host_on_one_port_can_be_read() {
    let layer = json!({"who": "machine", "name": "s", "level": "full",
        "rules": [{"id": "a", "answer": "never", "site": "*.example.com:8443"}]});
    let caller = Caller::read(&json!({"name": "Notes", "layers": [layer]})).unwrap();
    for (address, shut) in [("https://a.example.com:8443/", true), ("https://a.example.com/", false)] {
        let link = done(w(Role::Link, "Out").at(BANK).leads(address));
        let desk = desk(Kind::Browser, vec![w(Role::Page, "Bank").at(BANK), link], caller.clone());
        act(&desk, &Person::new(Said::Once), &click("Out"));
        assert_eq!(!ran(&desk), shut, "{address}");
    }
}

/// The tools for developers are as much in each frame as in the page, and a page around another that shows nothing doesn't
/// open the one in it.
#[test]
fn tools_and_empty_pages_open_no_closed_website() {
    const TOOLS: &str = "devtools://devtools/bundled/a.html";
    let tool = || done(w(Role::Button, "Soups").at(TOOLS));
    let shop = || w(Role::Page, "Shop").at(SHOP);
    let closed = || full(vec![never(None, site("bank.example.org"))]);
    for (what, all, shut) in [
        ("tools beside the bank", vec![w(Role::Page, "Bank").at(BANK), tool()], true),
        (
            "beside a page with the bank in it",
            vec![shop(), w(Role::Text, "a").framed(BANK, SHOP), tool()],
            true,
        ),
        ("beside the shop", vec![shop(), w(Role::Text, "a").at(SHOP), tool()], false),
        (
            "the bank in an empty page",
            vec![w(Role::Page, "").at("read://x"), done(w(Role::Button, "Soups").framed(BANK, "read://x"))],
            true,
        ),
        (
            "the shop beside an empty page",
            vec![shop(), done(w(Role::Button, "Soups").at(SHOP)), w(Role::Page, "").at("read://x")],
            false,
        ),
    ] {
        let desk = desk(Kind::Browser, all, closed());
        let out = act(&desk, &Person::new(Said::Once), &click("Soups")).text;
        assert_eq!(!ran(&desk), shut, "{what}: {out}");
    }
}
