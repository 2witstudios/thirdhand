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

/// What the text needs beyond the room there is for it, to the right. That is clipped, and with a website it's the part that says whose it is.
fn clipped(words: &str) -> i32 {
    let a = plan("An agent wants to do this in Browser:", words, &CODE);
    let room = a.place.right - a.place.left - 2 * a.margin;
    let mut r = RECT { left: 0, top: 0, right: room, bottom: 0 };
    // SAFETY: measures on the screen's own surface, which is given back.
    unsafe {
        let dc = GetDC(None);
        let was = SelectObject(dc, a.fonts.1.into());
        draw(dc, words, &mut r, LINES | DT_CALCRECT);
        SelectObject(dc, was);
        ReleaseDC(None, dc);
    }
    r.right - room
}

#[test]
fn no_name_is_wider_than_the_window() {
    let label = "w".repeat(63);
    let site = format!("{label}.{label}.{label}.{}", "w".repeat(61));
    assert_eq!(site.len(), 253, "the longest there is");
    let path = format!("C:\\{}\\report.pdf", "folder_without_a_space".repeat(11));
    for name in [site, path, "bank.example.net".into()] {
        assert!(clipped(&format!("Open and use {name}")) <= 0, "{name}");
    }
}

#[test]
fn a_question_that_the_screen_has_no_room_for_is_not_asked() {
    let of = |words: &str| plan("An agent wants to do this:", words, &CODE);
    // A page and a part of it on another website, each with the longest name there is and of the widest letters.
    let name = "W".repeat(253);
    assert!(of(&format!("Open and use {name}, and what it shows from {name}")).whole);
    // The most that a step shows, and a long window title with it.
    assert!(of(&"open the next page ".repeat(60)).whole);
    // More than a screen holds, and more than Windows can measure.
    assert!(!of(&"W".repeat(9000)).whole && !of(&"W".repeat(45_000)).whole);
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
