use engine::view::Role;

use super::*;

#[test]
fn a_key_that_changes_text_wants_a_field_and_never_a_password() {
    let of = |role, secure| Control { role, secure, ..Control::default() };
    let (field, secret, group) = (of(Role::Field, false), of(Role::Field, true), of(Role::Group, false));
    let may = |key: &str, at| may_go(&Chord::parse(key).unwrap(), at);
    for key in "a space delete cmd+v ctrl+y".split(' ') {
        for none in [None, Some(&group)] {
            assert!(matches!(may(key, none), Err(No::Front)), "{key} is judged again in front");
        }
        assert!(may(key, Some(&field)).is_ok());
    }
    for key in "ctrl+h ctrl+d ctrl+k ctrl+o ctrl+t ctrl+' ctrl+/".split(' ') {
        for none in [None, Some(&group), Some(&secret)] {
            assert!(matches!(may(key, none), Err(No::Cannot(_))), "{key} is refused, and says why");
        }
        assert!(may(key, Some(&field)).is_ok());
    }
    assert!(matches!(may("ctrl+y", Some(&secret)), Err(No::Cannot(_))));
    for key in "escape return tab left cmd+s cmd+k cmd+o ctrl+a ctrl+e ctrl+n".split(' ') {
        assert!([None, Some(&group), Some(&secret)].iter().all(|at| may(key, *at).is_ok()), "{key} goes on");
    }
}

#[test]
fn every_key_with_a_name_has_a_number() {
    let names = "return tab space delete backspace escape left right up down home end pageup pagedown";
    for name in names.split(' ').map(str::to_owned).chain((1..=20).map(|n| format!("f{n}"))) {
        assert!(Chord::parse(&name).is_ok() && named(&name).is_some(), "{name}");
    }
    assert_eq!((named("s"), named("f21"), named("f0")), (None, None, None));
}

/// A key and a menu item go by it: what is late could be a file's name that is being written.
#[test]
fn an_app_that_is_late_does_not_say_that_nothing_has_the_cursor() {
    assert!(matches!(known(Ok(Some(1))), Ok(Some(1))));
    assert!(matches!(known::<i32>(Err(Lost::Nothing)), Ok(None)));
    for lost in [Lost::Late, Lost::Refused, Lost::Unclear, Lost::Gone] {
        assert!(known::<i32>(Err(lost)).is_err());
    }
}
