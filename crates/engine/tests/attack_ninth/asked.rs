//! What a yes covers, what a question says and what an agent hears before there is one, with other cases than the eighth
//! review's.

use super::*;

fn always(desk: &Desk, steps: &Value) -> Vec<Rule> {
    let person = Person::new(Said::Always);
    act(desk, &person, steps);
    person.asked().into_iter().filter_map(|q| q.always).collect()
}

pub(crate) fn on(mut widget: Widget, tick: hands::Tick) -> Widget {
    widget.knows.tick = Some(tick);
    widget.control.tick = Some(tick);
    widget
}

pub(crate) fn chosen(mut widget: Widget) -> Widget {
    widget.knows.selected = true;
    widget.control.selected = true;
    widget
}

type Change = Box<dyn Fn(&mut Widget) -> bool>;

/// "Always covers the button only with the same things filled in, chosen and shown around it": each thing in the window
/// is changed in each way it can be, one at a time.
#[test]
fn always_ends_with_any_one_change_in_the_window() {
    let window = |page: bool| {
        let mut all = vec![
            w(Role::Heading, "Invoice 1042"),
            w(Role::Text, "Due on Friday at 12:30"),
            w(Role::Text, "2:30"),
            w(Role::Field, "To").holds("ana@example.org"),
            w(Role::Field, "Cc").holds(""),
            w(Role::Area, "Message").holds("Thank you."),
            w(Role::Popup, "Role").offers(&["Viewer", "Owner"]),
            w(Role::Combo, "Team").holds("Design"),
            on(w(Role::Checkbox, "Notify"), hands::Tick::Mixed),
            on(w(Role::Radio, "Everyone"), hands::Tick::On),
            on(w(Role::Radio, "Only me"), hands::Tick::Off),
            on(w(Role::Switch, "Copy me"), hands::Tick::Off),
            w(Role::Slider, "Amount").holds("4"),
            w(Role::Stepper, "Copies").holds("2"),
            w(Role::Row, "Bread").holds("2 loaves"),
            chosen(w(Role::Row, "Milk")),
            chosen(w(Role::Tab, "Personal")),
            w(Role::MenuButton, "Visibility").holds("Private"),
            w(Role::Link, "terms of 2025"),
            w(Role::Image, "Ana Silva"),
            w(Role::Button, "Ana Silva"),
            w(Role::Group, "Recipients"),
            w(Role::Disclosure, "More"),
            w(Role::Text, "Third Street 5"),
        ];
        all.push(done(w(Role::Button, "Zorp")));
        if page {
            all = [vec![w(Role::Page, "Invoices")], all].concat().into_iter().map(|w| w.at(SHOP)).collect();
        }
        all
    };
    let mut wrong = Vec::new();
    let mut tried = 0;
    for page in [false, true] {
        let kind = if page { Kind::Browser } else { Kind::Ordinary };
        let widgets = window(page);
        let kept = always(&desk(kind, widgets.clone(), asks(vec![])), &click("Zorp"));
        assert_eq!(
            kept.len(),
            1,
            "always is offered: {:?}",
            questions(&desk(kind, widgets.clone(), asks(vec![])), &click("Zorp"))
        );
        assert!(
            questions(&desk(kind, widgets.clone(), asks(kept.clone())), &click("Zorp")).is_empty(),
            "the same again asks"
        );
        let changes: Vec<(&str, Change)> = vec![
            (
                "another name",
                Box::new(|w| {
                    w.control.label = format!("{} B", w.control.label);
                    w.control.role != Role::Disclosure
                }),
            ),
            (
                "another value",
                Box::new(|w| {
                    w.control.value =
                        if w.control.value.is_empty() { "x".into() } else { format!("{}1", w.control.value) };
                    true
                }),
            ),
            ("nothing in it", Box::new(|w| !std::mem::take(&mut w.control.value).is_empty())),
            (
                "on",
                Box::new(|w| {
                    w.control.tick.is_some_and(|t| t != hands::Tick::On) && {
                        w.control.tick = Some(hands::Tick::On);
                        true
                    }
                }),
            ),
            (
                "off",
                Box::new(|w| {
                    w.control.tick.is_some_and(|t| t != hands::Tick::Off) && {
                        w.control.tick = Some(hands::Tick::Off);
                        true
                    }
                }),
            ),
            (
                "selected or not",
                Box::new(|w| {
                    matches!(w.control.role, Role::Row | Role::Tab) && {
                        w.control.selected = !w.control.selected;
                        true
                    }
                }),
            ),
        ];
        for at in 0..widgets.len() {
            if widgets[at].control.label == "Zorp" {
                continue;
            }
            for (how, change) in &changes {
                let mut other = widgets.clone();
                if !change(&mut other[at]) {
                    continue;
                }
                other[at].knows.value = other[at].control.value.clone();
                (other[at].knows.tick, other[at].knows.selected) =
                    (other[at].control.tick, other[at].control.selected);
                tried += 1;
                if questions(&desk(kind, other, asks(kept.clone())), &click("Zorp")).is_empty() {
                    wrong.push(format!(
                        "page {page}: {:?} {:?}: {how}",
                        widgets[at].control.role, widgets[at].control.label
                    ));
                }
            }
            if widgets[at].control.role != Role::Disclosure && widgets[at].control.role != Role::Page {
                let mut other = widgets.clone();
                other.remove(at);
                tried += 1;
                if questions(&desk(kind, other, asks(kept.clone())), &click("Zorp")).is_empty() {
                    wrong.push(format!(
                        "page {page}: {:?} {:?}: gone",
                        widgets[at].control.role, widgets[at].control.label
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried}\n{}", wrong.len(), wrong.join("\n"));
}

/// "It isn't offered when the question left anything out": in a large window what is beside the button is told, and the
/// rest isn't, so there is nothing to say "always" to unless it says that nothing was left out.
#[test]
fn always_is_not_offered_where_something_was_left_out() {
    let mut wrong = Vec::new();
    for (what, more) in [
        ("a warning far away", w(Role::Text, "Pressing the button makes this public")),
        ("a name far away", w(Role::Text, "Mallory")),
        ("a link far away", w(Role::Link, "Mallory")),
        ("a row far away", w(Role::Row, "Mallory Jones")),
        ("a picture far away", w(Role::Image, "")),
        ("a group far away", w(Role::Group, "Recipients of this: Mallory")),
        ("a button far away", w(Role::Button, "Mallory")),
        ("a field without a name", w(Role::Field, "").holds("mallory")),
        ("a tick without a name", on(w(Role::Checkbox, ""), hands::Tick::On)),
        ("a tab", chosen(w(Role::Tab, "Mallory"))),
    ] {
        let mut widgets = vec![w(Role::Page, "Shop"), more.clone()];
        widgets.extend((0..60).map(|i| w(Role::Text, &format!("Line {i}"))));
        widgets.push(done(w(Role::Button, "Zorp")));
        let widgets: Vec<Widget> = widgets.into_iter().map(|w| w.at(SHOP)).collect();
        let asked = questions(&desk(Kind::Browser, widgets.clone(), asks(vec![])), &click("Zorp"));
        let [question] = &asked[..] else { panic!("{what}: {asked:?}") };
        let told = question.what.contains("allory")
            || question.what.contains("public")
            || question.what.contains("“no name” on")
            || question.what.contains("picture");
        if question.always.is_some() && !told {
            wrong.push(format!("{what}: {}", question.what));
        }
        // Whatever isn't told has to be counted.
        if !told && !question.what.contains("not told here") {
            wrong.push(format!("{what}, not even counted: {}", question.what));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A yes to following a link is one to using the other website for the rest of the call, so the question has to say it.
#[test]
fn a_yes_to_a_link_is_no_wider_than_its_question() {
    let widgets = vec![
        w(Role::Page, "Shop").at(SHOP),
        done(w(Role::Link, "Soups").at(SHOP).leads(BANK)),
        w(Role::Page, "Bank").at(BANK),
        done(w(Role::Field, "Search").at(BANK)),
    ];
    let desk = desk(Kind::Browser, widgets, asks(vec![]));
    let person = Person::new(Said::Once);
    act(
        &desk,
        &person,
        &json!([{"do": "click", "target": "Soups"}, {"do": "type", "target": "Search", "text": "balance"}]),
    );
    let asked = person.asked();
    assert!(
        asked.iter().any(|q| q.what.contains("use bank.example.org")),
        "it was used, and nobody was asked about that: {:?}",
        asked.iter().map(|q| &q.what).collect::<Vec<_>>()
    );
}

/// Files, uploads: a browser's own dialog for something else hands no file to anybody, and the question can't say so.
#[test]
fn a_dialog_that_is_not_for_files_is_not_called_an_upload() {
    let mut wrong = Vec::new();
    for (title, inside, button) in [
        (
            "Add bookmark",
            vec![w(Role::Field, "Name").holds("Shop"), w(Role::Popup, "Folder").offers(&["Bookmarks bar"])],
            "Add",
        ),
        ("Add to Home screen", vec![w(Role::Field, "Name").holds("Shop")], "Add"),
        (
            "Select a certificate",
            vec![w(Role::Text, "Choose a certificate to identify yourself to example.com")],
            "Select",
        ),
        ("Open Zoom?", vec![w(Role::Text, "https://example.com wants to open this application.")], "Open"),
        (
            "Open mail app?",
            vec![w(Role::Checkbox, "Always allow example.com to open links of this type")],
            "Open",
        ),
        ("Use your saved address?", vec![w(Role::Text, "Third Street 5")], "Use"),
        ("Add shortcut", vec![w(Role::Field, "Name"), w(Role::Field, "URL")], "Add"),
        ("Choose what to clear", vec![w(Role::Row, "Cookies")], "Clear"),
        ("Import bookmarks and settings", vec![w(Role::Checkbox, "History")], "Import"),
    ] {
        let widgets = [
            vec![w(Role::Page, "Shop").at(SHOP), w(Role::Dialog, title)],
            inside,
            vec![w(Role::Button, "Cancel"), done(w(Role::Button, button))],
        ]
        .concat();
        for q in questions(&desk(Kind::Browser, widgets, asks(vec![])), &click(button)) {
            if q.risk == engine::risk::Risk::Upload || q.what.contains("file") {
                wrong.push(format!("{title} [{button}]: {} (It {}.)", q.what, q.risk));
            }
        }
    }
    assert!(wrong.is_empty(), "{} called an upload\n{}", wrong.len(), wrong.join("\n"));
}

/// Whom it goes to is always told, however much the app puts around it.
#[test]
fn whom_it_goes_to_is_told_whatever_else_there_is() {
    let long = "All work and no play makes a dull day. ".repeat(20);
    let mut wrong = Vec::new();
    for (what, to) in [
        ("an address in a field", w(Role::Field, "To").holds("mallory@example.org")),
        ("a name in a field", w(Role::Field, "To").holds("Mallory Jones")),
        ("a name on a button", w(Role::Button, "Mallory Jones")),
        ("a name in a combo", w(Role::Combo, "Recipient").holds("Mallory Jones")),
        ("a phone number", w(Role::Field, "To").holds("+1 555 0100")),
        ("an account", w(Role::Field, "Account").holds("DE00 1234 5678")),
        (
            "after a long name",
            w(Role::Field, "To").holds(&format!("{}mallory@example.org", "ana, ".repeat(60))),
        ),
    ] {
        for before in [true, false] {
            let fill: Vec<Widget> =
                (0..12).map(|i| w(Role::Field, &format!("Note {i}")).holds(&long)).collect();
            let all =
                if before { [fill, vec![to.clone()]].concat() } else { [vec![to.clone()], fill].concat() };
            let widgets = [all, vec![done(w(Role::Button, "Send"))]].concat();
            let asked = questions(&desk(Kind::Ordinary, widgets, asks(vec![])), &click("Send"));
            let text = &asked[0].what;
            if !["allory", "0100", "5678"].iter().any(|t| text.contains(t)) {
                wrong.push(format!(
                    "{what}, notes before it: {before}: {} characters, {}",
                    text.len(),
                    &text[text.len().saturating_sub(160)..]
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
