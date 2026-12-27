//! "Don't ask again" used for something else, and what the engine's own author tried after the review.

use super::*;

/// Says yes in the same way each time, and counts.
struct Says(Said, std::sync::Mutex<Vec<Question>>);
impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn button(label: &str) -> Control {
    c(2, Role::Button, label)
}

/// Whether a click on it runs, for someone who said of this one not to ask again.
fn kept(habit: &Rule, kind: Kind, control: &Control, rest: Vec<Control>) -> bool {
    let caller = common::keeps([habit.clone()]);
    let mut all = rest;
    all.push(control.clone());
    runs(kind, &caller, Action::Press(control.clone()), &view(all, None, None))
}

fn habit(label: &str) -> Rule {
    let all = view(vec![button(label)], None, None);
    let asked = question(judge(Kind::Ordinary, &Caller::default(), Action::Press(button(label)), &all));
    asked.always.unwrap()
}

#[test]
fn g1_always_counts_from_the_next_step_on_and_once_does_not() {
    for (said, times) in [(Said::Always, 1), (Said::Once, 3)] {
        let desk = desk(vec![w(Role::Button, "Enrich").does(did("enriched"))]);
        let person = Says(said, std::sync::Mutex::default());
        let steps = json!([{"do": "click", "target": "Enrich"}, {"do": "click", "target": "Enrich"},
            {"do": "click", "target": "Enrich"}]);
        let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "App", &steps);
        assert_eq!((desk.record().len(), person.1.lock().unwrap().len()), (3, times), "{}", out.text);
    }
}

#[test]
fn g2_always_is_once_where_one_rule_cannot_say_it() {
    let both = "Delete and send to everyone";
    let desk = desk(vec![w(Role::Button, both).does(did("deleted"))]);
    let person = Says(Said::Always, std::sync::Mutex::default());
    let steps = json!([{"do": "click", "target": both}, {"do": "click", "target": both}]);
    desk.engine.act(&Call { person: &person, ..desk.call() }, "App", &steps);
    let asked = person.1.into_inner().unwrap();
    assert_eq!(asked.len(), 2);
    assert!(asked.iter().all(|q| q.always.is_none()));
}

#[test]
fn g3_a_habit_is_for_one_control_only() {
    let one = habit("Enrich");
    assert!(kept(&one, Kind::Ordinary, &button("Enrich"), vec![]));
    for other in ["Enrich all", "Enrich\u{200b}", "Еnrich", "enrich", "Enrich\",\"x", "Delete", ""] {
        assert!(!kept(&one, Kind::Ordinary, &button(other), vec![]), "{other:?}");
    }
    assert!(!kept(&one, Kind::Ordinary, &c(2, Role::Link, "Enrich"), vec![]), "another role");
    assert!(!kept(&one, Kind::Browser, &page(button("Enrich")), vec![]), "a page of any site");
    let says_more = Control { value: "Delete".into(), ..button("Enrich") };
    assert!(!kept(&one, Kind::Ordinary, &says_more, vec![]), "its value says more");
}

#[test]
fn g4_a_habit_ends_where_the_window_warns() {
    let one = habit("Enrich");
    let warning = "You will be charged $500 for this.";
    assert!(!kept(&one, Kind::Ordinary, &button("Enrich"), vec![text(9, warning)]));
    let mut large: Vec<Control> = (100..160).map(|i| button_at(i, "Search")).collect();
    assert!(kept(&one, Kind::Ordinary, &button("Enrich"), large.clone()));
    large.push(text(9, warning));
    assert!(!kept(&one, Kind::Ordinary, &button("Enrich"), large), "in a large window too");
    let written = Control { value: "Dear all".into(), ..c(9, Role::Area, "Message") };
    assert!(!kept(&one, Kind::Ordinary, &button("Enrich"), vec![written]), "it may send what is written");
}

fn button_at(id: u64, label: &str) -> Control {
    c(id, Role::Button, label)
}

#[test]
fn g5_a_habit_does_not_reach_a_password_field() {
    let field = Control { secure: true, ..c(3, Role::Field, "Password") };
    let paste = button("Paste");
    let control = Some(json!(["test.app", "button", "Paste"]).to_string());
    let app = Where::App("test.app".into());
    let made_up = Rule { control, ..common::allows("made up", Some(What::Unclear), app) };
    let caller = Caller { kept: vec![made_up], ..Caller::at(Level::Full) };
    let all = view(vec![field, paste.clone()], Some(3), None);
    assert!(matches!(judge(Kind::Ordinary, &caller, Action::Press(paste), &all), Verdict::Never(_)));
}

#[test]
fn g6_a_menu_that_shows_things_can_hold_one_that_does_not() {
    let empty = view(vec![], None, None);
    let through = |path: &&&str| runs(Kind::Ordinary, &Caller::default(), menu(path), &empty);
    let risky = ["View > Developer > Allow scripts from other apps", "Window > Remote > Take control"];
    assert_eq!(risky.iter().filter(through).count(), 0);
    let ordinary = ["View > Zoom > 200%", "View > Sort By > Name", "View > Grid", "Window > Zoom"];
    assert_eq!(ordinary.iter().filter(through).count(), 4);
}

#[test]
fn g8_a_clock_goes_on_and_a_time_that_was_chosen_does_not() {
    let after = |role: Role, was: &str, is: &'static str| {
        let desk = desk(vec![w(role, "").holds(was), w(Role::Button, "Send").does(did("sent"))]);
        while_asked(&desk, &click("Send"), |world| {
            world.by_itself(1, Duration::ZERO, Does::Say(2, is.into()));
        });
        desk.record().len()
    };
    assert_eq!(after(Role::Text, "12:59", "1:00"), 1);
    assert_eq!(after(Role::Text, "9:04:59 AM", "9:05:01 AM"), 1);
    assert_eq!(after(Role::Text, "14:00", "15:00"), 0, "that much time didn't pass");
    assert_eq!(after(Role::Text, "", "14:00"), 0, "there was no clock");
    assert_eq!(after(Role::Field, "14:00", "14:01"), 0, "it was filled in");
}

#[test]
fn g7_a_letter_on_a_row_can_be_a_command() {
    let row = Control { selected: true, ..c(2, Role::Row, "Ana, hello") };
    let all = view(vec![row.clone()], Some(2), None);
    assert!(!runs(Kind::Ordinary, &Caller::default(), keys("e", &row), &all));
    assert!(!runs(Kind::Messenger, &Caller::default(), keys("e", &row), &all));
    assert!(runs(Kind::Files, &Caller::default(), keys("e", &row), &all));
}
