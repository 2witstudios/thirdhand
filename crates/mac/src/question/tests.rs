use objc2_core_foundation::CGSize;

use super::*;

const START: Moment = Moment(Duration::from_secs(100));

fn later(ms: u64) -> Moment {
    START + Duration::from_millis(ms)
}

/// Buttons 100 wide, 10 apart.
fn buttons(until_it_closes: bool) -> Buttons {
    let all = offered(until_it_closes).iter().zip(0u8..).map(|((answer, name), n)| {
        let left = f64::from(n) * 110.0;
        (*answer, *name, CGRect::new(CGPoint::new(left, 0.0), CGSize::new(100.0, 30.0)))
    });
    let mut b = Buttons::new(all.collect(), START);
    b.focus(true, START);
    b
}

fn click(b: &mut Buttons, x: f64, good: bool, ms: u64) -> Option<Pressed> {
    let at = CGPoint::new(x, 10.0);
    assert_eq!(b.mouse(true, at, good, later(ms)), None, "it is pressed when the button comes up");
    b.mouse(false, at, good, later(ms + 50))
}

const KEYS: [Key; 6] =
    [Key::Return, Key::Escape, Key::Space, Key::Tab { back: false }, Key::Tab { back: true }, Key::Other];

#[test]
fn until_it_closes_is_there_only_if_it_is_offered() {
    let names = |offer| offered(offer).iter().map(|(_, name)| *name).collect::<Vec<_>>();
    assert_eq!(names(false), ["Don’t allow", "Allow"]);
    assert_eq!(names(true), ["Don’t allow", "Allow once", "Allow until it closes"]);
    assert!(offered(false).iter().all(|(answer, _)| *answer != Pressed::UntilItCloses));
}

#[test]
fn only_its_own_button_gives_that_yes() {
    for offer in [false, true] {
        for x in 0..400u16 {
            let own = offer && (220..320).contains(&x);
            let said = click(&mut buttons(offer), x.into(), true, 1000);
            assert_eq!(said == Some(Pressed::UntilItCloses), own, "{offer} at {x}: {said:?}");
        }
    }
    // By keys: any four of them, in any order. Space has to come while that button is chosen.
    for n in 0..KEYS.len().pow(4) {
        let mut b = buttons(true);
        for place in 0..4u32 {
            let key = KEYS[n / KEYS.len().pow(place) % KEYS.len()];
            let own = key == Key::Space && b.chosen == 2;
            let said = b.key(key, true, later(1000 * (u64::from(place) + 1)));
            assert_eq!(said == Some(Pressed::UntilItCloses), own, "{key:?}: {said:?}");
            if said.is_some() {
                break;
            }
        }
    }
}

#[test]
fn return_and_escape_are_a_no_whatever_is_chosen() {
    for key in [Key::Return, Key::Escape] {
        for tabs in 0..4 {
            let mut b = buttons(true);
            for _ in 0..tabs {
                b.key(Key::Tab { back: false }, true, later(900));
            }
            assert_eq!(b.key(key, true, later(1000)), Some(Pressed::Dont));
        }
    }
    // Nothing is chosen but the no until the person chooses.
    assert_eq!(buttons(true).key(Key::Space, true, later(1000)), Some(Pressed::Dont));
}

#[test]
fn what_no_hand_did_does_nothing() {
    let mut b = buttons(true);
    for x in [10.0, 120.0, 230.0] {
        assert_eq!(click(&mut b, x, false, 1000), None);
    }
    for key in KEYS {
        assert_eq!(b.key(key, false, later(1000)), None);
    }
    assert_eq!((b.chosen, b.since), (0, START), "it doesn't choose or delay either");
    // One end by hand isn't enough.
    let on = CGPoint::new(120.0, 10.0);
    for (first, second) in [(true, false), (false, true)] {
        b.mouse(true, on, first, later(1000));
        assert_eq!(b.mouse(false, on, second, later(1050)), None);
    }
}

#[test]
fn a_click_begins_and_ends_on_one_button() {
    let mut b = buttons(true);
    let at = |x| CGPoint::new(x, 10.0);
    for (from, to) in [(10.0, 230.0), (230.0, 120.0), (105.0, 230.0), (230.0, 500.0)] {
        b.mouse(true, at(from), true, later(1000));
        assert_eq!(b.mouse(false, at(to), true, later(1050)), None, "{from} to {to}");
    }
    assert_eq!(b.mouse(false, at(230.0), true, later(1100)), None, "it never went down");
}

#[test]
fn it_has_to_stand_for_a_while_first() {
    let mut b = buttons(true);
    assert_eq!(click(&mut b, 120.0, true, 600), None);
    assert_eq!(b.key(Key::Return, true, later(600)), None);
    // Someone goes on typing.
    assert_eq!(b.key(Key::Other, true, later(1000)), None);
    assert_eq!(b.key(Key::Space, true, later(1600)), None);
    assert_eq!(b.key(Key::Return, true, later(1600)), None);
    assert_eq!(b.key(Key::Return, true, later(1701)), Some(Pressed::Dont));
    // Something moved it between the two ends of a click.
    let on = CGPoint::new(120.0, 10.0);
    b.mouse(true, on, true, later(3000));
    b.again(later(3010));
    assert_eq!(b.mouse(false, on, true, later(3800)), None);
    assert_eq!(click(&mut b, 120.0, true, 3900), Some(Pressed::Once));
}

#[test]
fn nothing_counts_without_the_focus_nor_just_after_it_came() {
    let mut b = buttons(true);
    b.key(Key::Tab { back: false }, true, later(900));
    b.focus(false, later(1000));
    assert_eq!(click(&mut b, 120.0, true, 5000), None);
    for key in KEYS {
        assert_eq!(b.key(key, true, later(5000)), None, "{key:?}");
    }
    b.focus(true, later(6000));
    assert_eq!(b.chosen, 0, "it begins at the no");
    // The click that brought the focus isn't an answer.
    assert_eq!(click(&mut b, 120.0, true, 6010), None);
    assert_eq!(b.key(Key::Space, true, later(6700)), None);
    assert_eq!(click(&mut b, 120.0, true, 6701), Some(Pressed::Once));
}

#[test]
fn the_time_starts_anew_but_not_for_ever() {
    let minute = Duration::from_secs(60);
    let mut state = State { stand: Stand::Up, up: START, since: START };
    assert!(!state.late(minute, later(59_999)) && state.late(minute, later(60_000)));
    state.since = later(59_000);
    assert!(!state.late(minute, later(118_999)) && state.late(minute, later(119_000)));
    state.since = later(290_000);
    assert!(!state.late(minute, later(299_999)) && state.late(minute, later(300_000)));
}

#[test]
fn the_first_answer_stays() {
    let long = Duration::from_secs(60);
    let one = shared();
    tell(&one, Stand::Over(Pressed::Dont));
    tell(&one, Stand::Up);
    tell(&one, Stand::Over(Pressed::UntilItCloses));
    assert_eq!(wait(&one, long, &|| true), Pressed::Dont);
    assert_eq!(wait(&shared(), long, &|| true), Pressed::Nothing);
}
