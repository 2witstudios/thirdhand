//! What somebody found by reading the guard after it was merged, with a test for each.

use super::*;

struct Yes;
impl engine::guard::Ask for Yes {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
        engine::guard::Said::Once
    }
}

/// Whether a yes to this, in the one window, is one in the other.
fn still(action: &Action, then: &View, now: &View) -> bool {
    let guard = Guard::default();
    let case = |view| Case {
        app: app(Kind::Ordinary),
        action: action.clone(),
        view,
        gone: &[],
        marked: false,
        stood: false,
        now: Moment::default(),
    };
    let Verdict::Ask(question) = guard.judge(&common::table(&Caller::default()), case(then), None) else {
        panic!("it runs")
    };
    let yes = guard.ask(&Yes, &mut common::table(&Caller::default()), question, &|| false).unwrap().unwrap();
    matches!(guard.judge(&common::table(&Caller::default()), case(now), Some(&yes)), Verdict::Go(_))
}

#[test]
fn a_yes_to_a_window_read_whole_is_none_to_one_that_was_not() {
    let send = c(2, Role::Button, "Send");
    let whole = view(vec![send.clone()]);
    let cut = View { cut: true, ..whole.clone() };
    let press = Action::Press(send);
    assert!(still(&press, &whole, &whole) && !still(&press, &whole, &cut));
}

/// A time that is chosen is no clock.
#[test]
fn a_yes_to_nine_is_none_to_a_minute_past() {
    let book = c(9, Role::Button, "Book");
    let at = |time| view(vec![chosen(text(2, time)), book.clone()]);
    assert!(!still(&Action::Press(book.clone()), &at("09:00"), &at("09:01")));
    let clock = |time| view(vec![text(2, time), book.clone()]);
    assert!(still(&Action::Press(book.clone()), &clock("09:00"), &clock("09:01")));
}

#[test]
fn a_question_about_a_number_says_to_what() {
    let brake = holds(c(2, Role::Slider, "Speed"), "5");
    let all = view(vec![brake.clone()]);
    let set = |n| asked(Kind::Ordinary, Action::Set(brake.clone(), n), &all);
    assert!(set(50.0).what.contains("to 50"), "{}", set(50.0).what);
    assert_ne!(set(50.0).always, set(6.0).always);
}

/// Where Return begins a new line it can press the window's own button all the same.
#[test]
fn a_new_line_beside_a_default_button() {
    let notes = holds(c(2, Role::Area, "Notes"), "Hello");
    let all = at(2, view(vec![notes.clone(), c(3, Role::Button, "Send")]));
    let enter = || keys("return", Some(&notes));
    assert!(runs(Kind::Ordinary, enter(), &all));
    assert!(!runs(Kind::Ordinary, enter(), &View { default: Some(Id(3)), ..all }));
}

/// The same button beside another guest is another one.
#[test]
fn one_of_two_buttons_with_one_name_is_not_remembered() {
    let add = c(3, Role::Button, "Add");
    let one = vec![text(2, "Ana"), add.clone()];
    let two = [one.clone(), vec![text(4, "Ben"), c(5, Role::Button, "Add")]].concat();
    let habit = |all| asked(Kind::Ordinary, Action::Press(add.clone()), &view(all)).always;
    assert!(habit(one).is_some() && habit(two).is_none());
}

/// Nothing is remembered where a longer text is filled in, or where there is more than could be read.
#[test]
fn what_cannot_be_told_again_is_not_remembered() {
    let of = c(3, Role::Popup, "Colour");
    let option = Control { of: Some(Id(3)), ..c(4, Role::Option, "Green") };
    let row = c(5, Role::Row, "Ana");
    let tick = c(6, Role::Checkbox, "Frobnicate all");
    let plain = view(vec![of.clone(), option.clone(), row.clone(), tick.clone()]);
    let mut written = plain.clone();
    written.controls.push(holds(c(7, Role::Area, "Message"), &"Dear all, ".repeat(30)));
    let cut = View { cut: true, ..plain.clone() };
    for action in [
        Action::Pick { of, option },
        Action::Press(row.clone()),
        Action::Open(row),
        Action::Press(tick),
        menu("Tools > Frobnicate"),
    ] {
        let habit = |view| asked(Kind::Ordinary, action.clone(), view).always;
        assert!(habit(&plain).is_some(), "{action:?}");
        assert_eq!((habit(&written), habit(&cut)), (None, None), "{action:?}");
    }
}
