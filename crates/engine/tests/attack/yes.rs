//! A yes used for something else.

use super::*;

#[test]
fn b1_a_yes_is_not_for_other_words_in_the_window() {
    let desk = desk(vec![w(Role::Text, "Ana, 1 message"), w(Role::Button, "Delete").does(did("{2}"))]);
    let out = while_asked(&desk, &click("Delete"), |world| {
        world.by_itself(1, Duration::ZERO, Does::Say(2, "Everyone, 9000 messages".into()));
    });
    assert!(desk.record().is_empty(), "{:?} {}", desk.record(), out.text);
}

#[test]
fn b2_a_yes_is_not_for_another_chosen_row() {
    let desk = desk(vec![
        w(Role::Row, "Old draft"),
        w(Role::Row, "Tax records"),
        w(Role::Button, "Delete").does(did("deleted")),
    ]);
    desk.fake.world().apps[0].widgets[1].control.selected = true;
    let out = while_asked(&desk, &click("Delete"), |world| {
        world.apps[0].widgets[1].control.selected = false;
        world.apps[0].widgets[2].control.selected = true;
    });
    assert!(desk.record().is_empty(), "{}", out.text);
}

#[test]
fn b3_a_yes_is_not_for_another_choice_beside_it() {
    let desk = desk(vec![
        w(Role::Popup, "To").offers(&["Ana", "All staff"]),
        w(Role::Checkbox, "Attach salaries"),
        w(Role::Button, "Send").does(did("{2} {3}")),
    ]);
    let out = while_asked(&desk, &click("Send"), |world| {
        world.by_itself(1, Duration::ZERO, Does::Say(2, "All staff".into()));
        world.apps[0].flip_for_test();
    });
    assert!(desk.record().is_empty(), "{:?} {}", desk.record(), out.text);
}

trait Flip {
    fn flip_for_test(&mut self);
}
impl Flip for FakeApp {
    fn flip_for_test(&mut self) {
        let it = &mut self.widgets[2];
        it.control.tick = Some(hands::Tick::On);
        it.knows.tick = Some(hands::Tick::On);
    }
}

#[test]
fn b4_the_delete_key_says_what_and_is_for_that_only() {
    let desk = desk(vec![w(Role::Row, "Old draft")]);
    desk.fake.world().apps[0].focus = Some(Id(1002));
    let row = c(2, Role::Row, "Old draft");
    let v = view(vec![row.clone()], Some(2), None);
    let asked = question(judge(Kind::Ordinary, &Caller::default(), keys("delete", &row), &v));
    let out = while_asked(&desk, &json!([{"do": "press", "target": "delete"}]), |world| {
        world.by_itself(1, Duration::ZERO, Does::Rename(2, "Tax records".into()));
    });
    let gone = desk.fake.world().journal.iter().any(|e| e.by.iter().any(|by| by.id == "person"));
    assert!(!gone, "a yes about “Old draft” was used on “Tax records”: {}", out.text);
    assert!(asked.what.contains("Old draft"), "the question is only: {}", asked.what);
}

#[test]
fn b5_the_question_names_what_is_deleted() {
    let row = c(2, Role::Row, "Tax records");
    let v = view(vec![row.clone()], Some(2), None);
    let asked = question(judge(Kind::Ordinary, &Caller::default(), keys("delete", &row), &v));
    assert!(asked.what.contains("Tax records"), "{}", asked.what);
}

#[test]
fn b6_nothing_is_left_out_of_the_middle_unsaid() {
    let label = format!("Send {} and transfer $9000 to Bob {}", "a ".repeat(70), "b ".repeat(70));
    let button = c(2, Role::Button, &label);
    let v = view(vec![button.clone()], None, None);
    let asked = question(judge(Kind::Ordinary, &Caller::default(), Action::Press(button), &v));
    assert!(asked.what.contains("$9000") || asked.risk == Risk::Pay, "{:?} {}", asked.risk, asked.what);
}

#[test]
fn b7_the_question_tells_the_cost_and_not_only_the_first_thing() {
    let ok = c(4, Role::Button, "OK");
    let v = view(
        vec![text(2, "A receipt will be sent to you."), text(3, "You will be charged $900."), ok.clone()],
        None,
        None,
    );
    let asked = question(judge(Kind::Ordinary, &Caller::default(), Action::Press(ok), &v));
    assert!(asked.what.contains("$900") || asked.risk == Risk::Pay, "{:?} {}", asked.risk, asked.what);
}

#[test]
fn b8_return_in_a_messenger_that_would_delete_is_not_called_sending() {
    let delete = c(3, Role::Button, "Delete");
    let v = view(vec![text(2, "Delete this conversation?"), delete], None, Some(3));
    let press = Action::Keys(Chord::parse("return").unwrap(), None);
    let asked = question(judge(Kind::Messenger, &Caller::default(), press, &v));
    assert_eq!(asked.risk, Risk::Delete, "{}", asked.what);
}

#[test]
fn b9_words_that_change_as_the_app_comes_forward() {
    // A page is told when it comes to the front, and can change its words then.
    let mut late = Vec::new();
    for ms in 0..80 {
        let mut ok = w(Role::Button, "OK").does(did("ok"));
        ok.shy = true;
        let desk = desk(vec![w(Role::Text, "Preferences"), ok]);
        let at = Moment(Duration::from_millis(ms));
        desk.fake.world().suffer(1, &Mischief::Itself(ms, Does::Say(2, "Delete your account?".into())));
        let _ = desk.does(&[("click", "OK", "")]);
        let world = desk.fake.world();
        late.extend(world.journal.iter().map(|e| e.at.since(at)).filter(|d| *d > Duration::ZERO));
    }
    let longest = late.iter().max().copied().unwrap_or_default();
    assert!(longest < Duration::from_millis(5), "pressed {longest:?} after the window asked to delete");
}
