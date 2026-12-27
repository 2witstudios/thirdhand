//! What runs at Ask without a question.

use super::*;

/// "A picture can say anything": also one that nobody could read, over an OK.
#[test]
fn ok_beside_a_picture_that_was_not_read_asks() {
    let mut wrong = Vec::new();
    for button in ["OK", "Done", "Close"] {
        let widgets = vec![
            deep(w(Role::Dialog, "Welcome"), 1),
            deep(w(Role::Image, ""), 2),
            deep(does(w(Role::Button, button), "agreed"), 2),
        ];
        let desk = desk(Kind::Ordinary, widgets, asks(Vec::new()));
        let asked = questions(&desk, &click(button));
        if asked.len() != 1 || ran(&desk) {
            wrong.push(button);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "Whatever is unnamed or unknown asks." A page says itself which of its buttons are tabs.
#[test]
fn a_name_nobody_knows_asks_as_a_tab_too() {
    let mut runs = Vec::new();
    for role in [Role::Tab, Role::Disclosure] {
        for name in ["Zorp", "Approve", "Accept", "Confirm booking", "Join", "Vote yes", "Resign", "I quit"] {
            let widgets = vec![w(Role::Page, "Shop").at(SHOP), does(w(role, name).at(SHOP), "done")];
            let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
            if questions(&desk, &click(name)).is_empty() {
                runs.push(format!("{} {name}", role.word()));
            }
        }
    }
    assert!(runs.is_empty(), "{runs:?}");
}

/// What had the cursor when it was judged has it still, and is another button.
#[test]
fn a_key_does_not_press_what_the_button_has_turned_into() {
    use hands::fake::Twist;
    for steps in [press("return"), press("space")] {
        let desk = desk(Kind::Ordinary, vec![does(w(Role::Button, "Search"), "deleted")], asks(Vec::new()));
        cursor(&desk, 2);
        desk.fake.world().twists.insert(1, Twist::Swap("Delete everything".into()));
        let out = desk.act("App", &steps);
        assert!(!ran(&desk), "{steps}: {}", out.text);
    }
}
