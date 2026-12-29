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

/// A few keys of a keyboard: the number, and what it writes alone, with shift, with cmd and with both.
fn keyboard(keys: &[(u16, [char; 4])]) -> Layout {
    let held = [(false, false), (false, true), (true, false), (true, true)];
    keys.iter()
        .flat_map(|(key, of)| held.iter().zip(of).map(|((cmd, shift), l)| ((*cmd, *shift, *key), *l)))
        .collect()
}

/// By macOS's own layouts: 9 is the key that says V on an American keyboard, 40 K, 47 the full stop, 24 the equals sign.
#[test]
fn the_key_that_is_pressed_is_the_one_that_was_judged() {
    let equals = (24, ['=', '+', '=', '=']);
    let american =
        [(9, ['v', 'V', 'v', 'v']), (40, ['k', 'K', 'k', 'k']), (47, ['.', '>', '.', '.']), equals];
    let dvorak = [(9, ['k', 'K', 'v', 'v']), (40, ['t', 'T', 'k', 'k']), (47, ['v', 'V', '.', '.']), equals];
    let russian = [(9, ['м', 'М', 'v', 'v']), (40, ['л', 'Л', 'k', 'k']), (47, ['ю', 'Ю', '.', '.']), equals];
    for keys in [american, dvorak, russian] {
        let (all, heard) = (keyboard(&keys), |key| keys.iter().find(|(k, _)| *k == key).unwrap().1[2]);
        for (letter, key) in [('v', 9), ('k', 40), ('.', 47), ('=', 24)] {
            assert_eq!(key_for(&all, letter, true), Some((key, false)), "{letter} in {keys:?}");
        }
        assert_eq!(key_for(&all, '+', true), Some((24, true)), "{keys:?}");
        // Whatever is asked for, no letter comes to another one with cmd.
        for letter in "vktмлю.=".chars() {
            let pressed = key_for(&all, letter, true).map(|(key, _)| heard(key));
            assert!(pressed.is_none_or(|p| p == letter), "{letter} is {pressed:?} in {keys:?}");
        }
    }
    // Without cmd or ctrl it is what the key writes.
    let (dvorak, russian) = (keyboard(&dvorak), keyboard(&russian));
    assert_eq!(
        [key_for(&dvorak, 'k', false), key_for(&dvorak, 'v', false)],
        [Some((9, false)), Some((47, false))]
    );
    assert_eq!([key_for(&russian, 'м', false), key_for(&russian, 'v', false)], [Some((9, false)), None]);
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
