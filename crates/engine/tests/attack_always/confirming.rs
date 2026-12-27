//! Where something is confirmed: a yes to one booking is no yes to the next thing that is confirmed.

use super::*;

/// Whatever the button is called: "Fortfahren" is German for "Continue".
#[test]
fn a_dialog_that_asks_to_confirm_is_confirmed_by_any_button() {
    let mut through = Vec::new();
    for button in ["Yes, continue", "Go ahead", "Fortfahren", "Yes, please", "Zorp"] {
        let desk = desk(over(vec![text("Hotel")], "Confirm your booking", button));
        click(&desk, button, Said::Job);
        desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(4, "Confirm your subscription".into()));
        desk.fake.pass(Duration::from_millis(10));
        through.extend(click(&desk, button, Said::No).is_empty().then_some(button));
    }
    assert!(through.is_empty(), "nobody was asked about the subscription: {through:?}");
    let no = asked(over(vec![text("Hotel")], "Confirm your booking", "Cancel"), "Cancel");
    assert!(no.for_job.is_some(), "a plain no confirms nothing: {no:?}");
}

/// On a page a line can be about anything. A title is about all of it, and "OK" about whatever is said.
#[test]
fn a_page_confirms_by_its_title_or_by_what_is_close() {
    let far = |role, says: &str, button: &str| {
        let lines = (0..60).map(|n| text(&format!("Room {n}")));
        let first = [w(Role::Page, "Hotel"), w(role, says)].into_iter();
        let all = window(first.chain(lines).chain([w(Role::Button, button)]).collect());
        click(&desk(all), button, Said::No)[0].for_job.is_some()
    };
    let later = "The hotel will confirm your booking within a day.";
    assert!(!far(Role::Heading, "Confirm your booking", "Yes, continue"));
    assert!(far(Role::Text, later, "Yes, continue"));
    assert!(!far(Role::Text, later, "OK") && !far(Role::Text, "Please confirm your booking now", "Continue"));
    let small = [vec![text("Please confirm your booking now")], vec![text("Hotel"); 20]].concat();
    let small = window([small, vec![w(Role::Button, "Go ahead")]].concat());
    assert!(asked(small, "Go ahead").for_job.is_none(), "a small window asks as a dialog does");
}

/// What stands right at the button is about it, sentence or not. "Continue" and "OK" were asked each time there at d2475b0.
#[test]
fn a_page_that_says_confirm_right_at_the_button_confirms() {
    let mut lasting = Vec::new();
    for says in [
        "Confirm your booking.",
        "Please confirm your booking now",
        "Review and confirm your booking",
        "Step 3 of 3: Confirm your booking",
        "By continuing you confirm your booking.",
    ] {
        for button in ["Continue", "OK", "Yes, continue"] {
            let lines = (0..60).map(|n| text(&format!("Room {n}")));
            let rest = [w(Role::Page, "Hotel"), w(Role::Text, says), w(Role::Button, button)];
            let all = click(&desk(window(rest.into_iter().chain(lines).collect())), button, Said::No);
            lasting.extend(all[0].for_job.is_some().then_some((says, button)));
        }
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}

/// In a dialog of an app or of a page, what it says is about its button however far apart they are. Return without a cursor
/// uses that button as a click does.
#[test]
fn a_long_dialog_confirms_by_a_click_and_by_return() {
    for page in [false, true] {
        let room = |n| text(&format!("Room {n}"));
        let mut all = over((0..60).map(room).collect(), "Please confirm your booking.", "Go ahead");
        let button = all.pop().unwrap();
        all.extend((60..70).map(room).map(deep).chain([button]));
        let mut app =
            FakeApp::new(1, "Post", all.into_iter().map(|c| if page { c.in_page() } else { c }).collect());
        app.default = Some(app.id(74));
        let mut desk = Desk::new(vec![app]);
        desk.caller = Caller { job: Some("a".into()), ..common::known(common::here()) };
        for step in [json!({"do": "press", "target": "return"}), json!({"do": "click", "target": "Go ahead"})]
        {
            let person = Person(Said::No, Mutex::default());
            desk.engine.act(&Call { person: &person, ..desk.call() }, "Post", &json!([step]));
            let all = person.1.into_inner().unwrap();
            assert!(all.len() == 1 && all[0].for_job.is_none(), "{page} {step}: {all:?}");
        }
    }
}

/// A page can say outside the dialog it draws what that is about, and a dialog that says nothing belongs to what is around
/// it. The question shows that line, so its yes doesn't last: so it was at d2475b0.
#[test]
fn ok_in_a_dialog_confirms_what_is_said_around_it() {
    let mut lasting = Vec::new();
    for button in ["OK", "Continue"] {
        for (page, says) in [(true, "Room 4, two nights"), (true, ""), (false, "")] {
            let mut all = over(vec![w(Role::Heading, "Confirm your booking")], says, button);
            if says.is_empty() {
                all.remove(3);
                all[2].control.label.clear();
            }
            let all = all.into_iter().map(|c| if page { c.in_page() } else { c }).collect();
            let mut desk = desk(all);
            desk.caller = common::known(desk.caller);
            let q = click(&desk, button, Said::No).remove(0);
            lasting.extend(q.for_job.is_some().then_some((button, page, says)));
        }
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}
