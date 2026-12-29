use super::*;

struct Never;

impl crate::Window for Never {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::Nobody
    }
    fn confirm(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> bool {
        false
    }
}

/// The person is asked once more because something changed. Meanwhile a question about thirdhand itself waits for its turn:
/// with the place given back in between, this one would be refused.
#[test]
fn the_place_is_not_given_back_between_two_questions_of_a_step() {
    let place = Place::default();
    let mine = OwnWindow::new(&Never, Duration::ZERO, &|_| {}, &place);
    assert!(mine.holds(true));
    let own = place.own();
    assert!(mine.holds(true) && mine.holds(false), "also when its next one is for the window alone");
    drop(own);
    assert!(place.phone().is_none() && place.window().is_none());
    mine.settled();
    assert!(place.phone().is_some(), "free again");
    // One that was for the window alone is exchanged, if nobody else is there.
    assert!(mine.holds(false));
    assert!(place.phone().is_none() && place.window().is_some());
    assert!(mine.holds(true));
    assert!(place.window().is_none());
    mine.settled();
    let _other = place.window();
    assert!(mine.holds(false) && !mine.holds(true), "somebody else's stands in the window");
}
