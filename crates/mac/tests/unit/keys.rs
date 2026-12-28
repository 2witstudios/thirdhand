use super::*;

#[test]
fn every_key_with_a_name_has_a_number() {
    let names = "return tab space delete backspace escape left right up down home end pageup pagedown";
    for name in names.split(' ').map(str::to_owned).chain((1..=20).map(|n| format!("f{n}"))) {
        assert!(Chord::parse(&name).is_ok() && named(&name).is_some(), "{name}");
    }
    assert_eq!((named("s"), named("f21"), named("f0")), (None, None, None));
}
