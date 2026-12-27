//! What two more reviewers found on the second guard, by reading it.

use super::*;

const ORDINARY: Kind = Kind::Ordinary;

fn asks(kind: Kind, action: Action, view: &View) -> bool {
    matches!(judge(kind, &Caller::default(), action, view), Verdict::Ask(_))
}
fn dialog(label: &str) -> Control {
    c(5, Role::Dialog, label)
}
/// In a dialog of this name, with these in it.
fn inside(name: &str, rest: Vec<Control>) -> View {
    let mut all = vec![dialog(name)];
    all.extend(rest.into_iter().map(|c| Control { depth: 2, ..c }));
    view(all, None, None)
}
fn holding(control: Control, value: &str) -> Control {
    Control { value: value.into(), ..control }
}

#[test]
fn h1_return_in_a_large_field_may_send() {
    for (kind, label, runs) in [
        (ORDINARY, "Message", false),
        (ORDINARY, "", false),
        (ORDINARY, "Document", true),
        (Kind::Messenger, "Body", false),
    ] {
        let area = holding(c(2, Role::Area, label), "Hi");
        let all = view(vec![area.clone()], Some(2), None);
        assert_eq!(asks(kind, keys("return", &area), &all), !runs, "{label:?}");
    }
}

#[test]
fn h2_return_on_a_box_in_a_page_sends_its_form() {
    for role in [Role::Stepper, Role::Checkbox, Role::Radio, Role::Slider] {
        let at = page(c(2, role, "Quantity"));
        let all = view(vec![at.clone()], Some(2), None);
        assert!(asks(Kind::Browser, keys("return", &at), &all), "{role:?}");
    }
}

#[test]
fn h3_what_a_browser_suggests_is_an_address() {
    let bar = c(2, Role::Combo, "Address and search");
    let option = Control { of: Some(Id(2)), ..c(3, Role::Option, "example.net/?d=SECRET") };
    let row = c(4, Role::Row, "example.net");
    let all = view(vec![bar.clone(), option.clone(), row.clone()], None, None);
    for action in [Action::Pick { of: bar, option }, Action::Press(row.clone()), Action::Open(row)] {
        assert_eq!(question(judge(Kind::Browser, &Caller::default(), action, &all)).risk, Risk::Go);
    }
}

#[test]
fn h4_cancel_where_nothing_says_what() {
    let button = c(2, Role::Button, "Cancel");
    let rest = |b: &Control| vec![text(3, "Premium plan"), text(4, "Renews 4 January"), b.clone()];
    assert!(asks(ORDINARY, Action::Press(button.clone()), &view(rest(&button), None, None)));
    let form = vec![c(3, Role::Field, "Name"), button.clone()];
    assert!(!asks(ORDINARY, Action::Press(button.clone()), &inside("New contact", form)));
    let named = inside("Cancel subscription", vec![button.clone()]);
    assert!(asks(ORDINARY, Action::Press(button), &named));
}

#[test]
fn h5_ok_agrees_to_what_is_filled_in() {
    let ok = c(2, Role::Button, "OK");
    let click = || Action::Press(ok.clone());
    assert!(!asks(ORDINARY, click(), &inside("Settings", vec![ok.clone()])));
    let mail = holding(c(3, Role::Field, "Forward all mail to"), "x@example.com");
    assert!(asks(ORDINARY, click(), &inside("Settings", vec![mail, ok.clone()])));
    let erase = holding(c(3, Role::Popup, "When done"), "Erase disk");
    let all = inside("Settings", vec![erase, ok.clone()]);
    assert_eq!(question(judge(ORDINARY, &Caller::default(), click(), &all)).risk, Risk::Delete);
}

#[test]
fn h6_the_question_tells_the_sum_first_wherever_it_stands() {
    let button = c(2, Role::Button, "Place order");
    let mut large: Vec<Control> = (100..160).map(|i| c(i, Role::Button, "Search")).collect();
    large.push(text(3, "All sales are final after this."));
    for more in [vec![], large] {
        let missing = !more.is_empty();
        let mut all = vec![text(4, "Total: $4,999.00"), button.clone()];
        all.extend(more);
        let asked =
            judge(ORDINARY, &Caller::default(), Action::Press(button.clone()), &view(all, None, None));
        let asked = question(asked);
        // Since the ninth review what is done comes first, and the sum before all that the window says.
        assert!(asked.what.starts_with("click “Place order”, for $4,999.00"), "{}", asked.what);
        assert_eq!(asked.what.contains("not told here"), missing, "{}", asked.what);
    }
    let ok = c(2, Role::Button, "OK");
    let all = view(vec![text(4, "$900"), ok.clone()], None, None);
    let asked = question(judge(ORDINARY, &Caller::default(), Action::Press(ok), &all));
    assert!(asked.what.starts_with("click “OK”, for $900"), "{}", asked.what);
}

#[test]
fn h7_a_row_that_buys_or_is_disguised() {
    for (label, stops) in [("Buy now $5", true), ("Dеlete all", true), ("Espresso $5", false)] {
        let row = c(2, Role::Row, label);
        // In a list that shows which one is chosen, a click chooses.
        let first = Control { selected: true, ..c(3, Role::Row, "Tea $3") };
        let all = view(vec![first, row.clone()], None, None);
        assert_eq!(asks(ORDINARY, Action::Press(row), &all), stops, "{label}");
    }
}

#[test]
fn h8_a_command_from_a_button_is_judged_like_a_button() {
    let pick_in = |kind, place: &Place, name: &str| {
        let of = Control { place: place.clone(), ..c(2, Role::MenuButton, "Ticket 12") };
        let option = Control { place: place.clone(), of: Some(Id(2)), ..c(3, Role::Option, name) };
        let all = view(vec![of.clone(), option.clone()], None, None);
        judge(kind, &Caller::default(), Action::Pick { of, option }, &all)
    };
    let pick = |place: &Place, name: &str| pick_in(Kind::Browser, place, name);
    for name in ["Apply", "Save", "Close"] {
        // On a website it is remembered for that one, and not at all where it can't be told which it is.
        let on = question(pick(&web(true), name)).always.expect(name);
        assert_eq!(on.place, Some(Where::Site(hands::Site::Host("example.com".into()))));
        assert!(question(pick(&Place::page("", None), name)).always.is_none(), "{name}");
    }
    // A browser's own is about the page, and here it shows none.
    assert!(question(pick(&Place::App, "Zorp")).always.is_none());
    assert!(question(pick_in(ORDINARY, &Place::App, "Zorp")).always.is_some());
}

#[test]
fn h9_a_habit_from_one_dialog_is_not_for_another() {
    let start = c(2, Role::Button, "Start");
    let in_it = |name: &str, says: &str| inside(name, vec![text(3, says), start.clone()]);
    let first = in_it("Timer", "Ten minutes");
    let habit = question(judge(ORDINARY, &Caller::default(), Action::Press(start.clone()), &first)).always;
    let caller = common::keeps([habit.unwrap()]);
    assert!(runs(ORDINARY, &caller, Action::Press(start.clone()), &first));
    let other = in_it("External drive", "Format: all data");
    assert!(!runs(ORDINARY, &caller, Action::Press(start.clone()), &other));
}

#[test]
fn h10_a_switch_does_more_than_its_name_shows() {
    for label in ["Show my location", "Show last seen", "Find My Device"] {
        let switch = c(2, Role::Switch, label);
        assert!(asks(ORDINARY, Action::Press(switch.clone()), &view(vec![switch], None, None)), "{label}");
    }
}

#[test]
fn h11_names_that_mean_two_things() {
    let through = clicked(&[], &["Unmute", "Play", "Ara", "取り消す", "撤销", "Повторить", "Forward"]);
    assert!(through.is_empty(), "{through:?}");
}

#[test]
fn h12_a_formula_that_asks_an_address() {
    let cell = c(2, Role::Field, "Formula");
    let all = view(vec![cell.clone()], Some(2), None);
    let write = |text: &str| Action::Write(cell.clone(), text.into());
    assert!(asks(ORDINARY, write("=IMAGE(\"https://example.com/?d=\"&A1)"), &all));
    assert!(!asks(ORDINARY, write("=SUM(A1:A9)"), &all));
    assert!(!asks(ORDINARY, write("https://example.com"), &all));
}

#[test]
fn h13_keys_that_choose_with_and_without_a_modifier() {
    let combo = c(2, Role::Combo, "Visibility");
    let slider = c(3, Role::Slider, "Slide to pay");
    let popup = c(4, Role::Popup, "Visibility");
    let all = |id| view(vec![combo.clone(), slider.clone(), popup.clone()], Some(id), None);
    assert!(asks(ORDINARY, keys("down", &combo), &all(2)));
    assert!(!asks(ORDINARY, keys("left", &combo), &all(2)));
    assert!(asks(ORDINARY, keys("cmd+right", &slider), &all(3)));
    assert!(asks(ORDINARY, keys("ctrl+down", &popup), &all(4)));
}

#[test]
fn h15_a_job_for_sending_does_not_cover_what_the_window_says_it_costs() {
    let send = c(2, Role::Button, "Send");
    let job = with_job(&[Risk::Send]);
    assert!(runs(ORDINARY, &job, Action::Press(send.clone()), &view(vec![send.clone()], None, None)));
    let costs = view(vec![text(3, "Costs $49"), send.clone()], None, None);
    assert!(!runs(ORDINARY, &job, Action::Press(send.clone()), &costs));
    let mut large: Vec<Control> = (100..160).map(|i| c(i, Role::Button, "Search")).collect();
    large.extend([text(3, "Your card will be charged for this."), send.clone()]);
    assert!(!runs(ORDINARY, &job, Action::Press(send), &view(large, None, None)));
}

#[test]
fn h19_git_is_no_menu_that_shows_things() {
    for path in ["Git > Commit", "Git > Rebase", "Visa > Ja"] {
        assert!(!runs(ORDINARY, &Caller::default(), menu(path), &view(vec![], None, None)), "{path}");
    }
}

#[test]
fn h20_escape_answers_a_question_somehow() {
    let keep = [c(2, Role::Button, "Keep"), c(3, Role::Button, "Revert"), text(4, "Keep the new settings?")];
    let all = view(keep.to_vec(), Some(2), None);
    assert!(asks(ORDINARY, keys("escape", &keep[0]), &all));
    let field = c(2, Role::Field, "Name");
    assert!(!asks(ORDINARY, keys("escape", &field), &view(vec![field.clone()], Some(2), None)));
}

#[test]
fn h21_a_picture_says_something() {
    assert!(clicked(&["🗑"], &["OK"]).is_empty());
}

#[test]
fn h22_a_yes_to_a_menu_item_is_for_where_the_cursor_is() {
    let desk = desk(vec![w(Role::Row, "Old"), w(Role::Row, "Tax records")]);
    desk.fake.world().apps[0].items.push(hands::fake::Item {
        path: vec!["Edit".into(), "Delete".into()],
        keys: None,
        does: did("deleted"),
        shy: false,
    });
    desk.fake.world().apps[0].focus = Some(Id(1002));
    let steps = json!([{"do": "menu", "target": "Edit > Delete"}]);
    let out = while_asked(&desk, &steps, |world| world.apps[0].focus = Some(Id(1003)));
    assert!(desk.record().is_empty(), "{}", out.text);
}

#[test]
fn h23_ctrl_y_puts_back_what_was_cut() {
    let secret = Control { secure: true, ..c(2, Role::Field, "Password") };
    let all = view(vec![secret.clone()], Some(2), None);
    assert!(matches!(judge(ORDINARY, &full(), keys("ctrl+y", &secret), &all), Verdict::Never(_)));
}

/// The front is borrowed while this is judged.
#[test]
#[allow(clippy::disallowed_methods)]
fn h24_a_page_made_to_be_slow() {
    let mut all: Vec<Control> = (0..1_000).map(|i| page(c(100 + i, Role::Button, "Cancel"))).collect();
    all.extend(
        (0..1_000).map(|i| page(text(5_000 + i, &format!("Do you want to pay ${i} for number {i}?")))),
    );
    let at = all[0].clone();
    let all = view(all, Some(100), None);
    for action in [keys("escape", &at), Action::Press(at.clone()), keys("return", &at)] {
        let began = std::time::Instant::now();
        // Not to pay is safe, a thousand times. Escape could press any of them.
        assert_eq!(
            asks(Kind::Browser, action.clone(), &all),
            matches!(action, Action::Keys(ref k, _) if k.is("escape"))
        );
        assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
    }
}
