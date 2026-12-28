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
    let named = Control { label: "Password".into(), ..of(Role::Field, false) };
    let picture = of(Role::Image, false);
    for (at, what) in [(&named, "a field that shows a password"), (&picture, "a picture")] {
        assert!(matches!(may("ctrl+k", Some(at)), Err(No::Cannot(_))), "{what} takes no such key");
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

#[test]
fn no_app_named_is_not_another_app() {
    assert!(matches!(gets_keys(Some(7), 7, true), Ok(true)));
    assert!(matches!(gets_keys(Some(8), 7, false), Err(No::Changed)));
    assert!(matches!(gets_keys(None, 7, false), Ok(false)));
    assert!(matches!(gets_keys(None, 7, true), Err(No::Cannot(_))));
}
