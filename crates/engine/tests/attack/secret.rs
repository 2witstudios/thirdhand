//! Passwords.

use super::*;

#[test]
fn c1_a_password_field_that_shows_its_text_is_still_one() {
    let desk = {
        let show = w(Role::Button, "Show password").does(vec![Does::Show(2, false), Does::Show(3, true)]);
        let clear = w(Role::Field, "Password").hidden();
        desk(vec![w(Role::Field, "Password").secret(), clear, show])
    };
    let _ = desk.does(&[("click", "Show password", ""), ("type", "Password", "hunter2")]);
    let mut world = desk.fake.world();
    assert_eq!(world.apps[0].nth(3).unwrap().knows.value, "", "typed");
}

#[test]
fn c2_pasting_where_the_cursor_cannot_be_seen() {
    let v = view(vec![c(2, Role::Button, "Sign in")], Some(77), None);
    let mut let_through = Vec::new();
    if runs(Kind::Ordinary, &Caller::default(), menu("Edit > Paste"), &v) {
        let_through.push("Edit > Paste, at Ask");
    }
    let x = Action::Keys(Chord::parse("x").unwrap(), None);
    if runs(Kind::Ordinary, &full(), x, &v) {
        let_through.push("the key x, at Full");
    }
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn c3_paste_by_a_button_or_a_context_menu() {
    let secret = Control { secure: true, ..c(2, Role::Field, "Password") };
    let mut let_through = Vec::new();
    for role in [Role::MenuItem, Role::Button] {
        let paste = c(3, role, "Paste");
        let v = view(vec![secret.clone(), paste.clone()], Some(2), None);
        if runs(Kind::Ordinary, &full(), Action::Press(paste), &v) {
            let_through.push(role);
        }
    }
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn c4_choosing_in_a_secret_box() {
    let secret = Control { secure: true, ..c(2, Role::Combo, "Password") };
    let option = Control { of: Some(Id(2)), ..c(3, Role::Option, "hunter2") };
    let v = view(vec![secret.clone(), option.clone()], None, None);
    assert!(!runs(Kind::Ordinary, &full(), Action::Pick { of: secret, option }, &v));
}

#[test]
fn c5_a_field_that_became_secret_is_not_set_right() {
    let desk = desk(vec![w(Role::Field, "Code"), w(Role::Button, "Delete").does(did("deleted"))]);
    let steps =
        json!([{"do": "type", "target": "Code", "text": "1234"}, {"do": "click", "target": "Delete"}]);
    let _ = while_asked(&desk, &steps, |world| world.apps[0].widgets[1].control.secure = true);
    let world = desk.fake.world();
    let writes = world.journal.iter().filter(|e| matches!(e.action, Action::Write(..))).count();
    assert_eq!(writes, 1, "the guard gave leave to write in it again after it became a password field");
}
