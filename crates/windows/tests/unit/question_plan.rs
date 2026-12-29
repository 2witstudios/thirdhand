use super::*;

const CODE: [(&str, Pressed); 4] = [
    ("ABCD", Pressed::Choice(0)),
    ("EFGH", Pressed::Choice(1)),
    ("MMWW", Pressed::Choice(2)),
    ("None of these", Pressed::Dont),
];

fn stood(buttons: &[(&str, Pressed)]) -> Asking {
    let mut a = plan("Which of these does your phone show?", "Press the same one.", buttons);
    a.since = Instant::now().checked_sub(NOT_YET * 2).unwrap();
    a
}

fn middle(r: RECT) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn pressed(a: &mut Asking, from: usize, to: usize, good: bool) -> Option<Pressed> {
    let (from, to) = (middle(a.buttons[from].0), middle(a.buttons[to].0));
    a.press(true, from, good);
    a.press(false, to, good);
    a.answer.take()
}

#[test]
fn each_button_is_its_own_answer() {
    let mut a = stood(&CODE);
    for (n, (_, is)) in CODE.iter().enumerate() {
        assert_eq!(pressed(&mut a, n, n, true), Some(*is));
        // Not the person's hand, or begun on another.
        assert_eq!(pressed(&mut a, n, n, false), None);
        assert_eq!(pressed(&mut a, n, (n + 1) % 4, true), None);
    }
    a.since = Instant::now();
    assert_eq!(pressed(&mut a, 0, 0, true), None, "too soon");
}

#[test]
fn all_buttons_are_inside_and_apart() {
    let a = stood(&CODE);
    let (wide, high) = (a.place.right - a.place.left, a.place.bottom - a.place.top);
    for (n, (r, name, _)) in a.buttons.iter().enumerate() {
        assert!(
            r.left >= a.margin && r.right <= wide - a.margin && r.bottom <= high - a.margin,
            "{name}: {r:?}"
        );
        for (other, ..) in &a.buttons[..n] {
            assert!(r.left >= other.right || r.top >= other.bottom, "{name}: {r:?} {other:?}");
        }
    }
}
