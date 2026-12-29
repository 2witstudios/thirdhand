use super::*;

/// There is one turn for the whole program, so each test has it to itself.
static ALONE: Mutex<()> = Mutex::new(());

#[test]
fn whoever_waits_for_their_turn_can_be_stopped() {
    let _alone = crate::lock(&ALONE);
    let first = Turn::take(&|| false);
    assert!(first.is_some());
    let looks = std::cell::Cell::new(0);
    let over = || {
        looks.set(looks.get() + 1);
        looks.get() > 3
    };
    assert!(Turn::take(&over).is_none());
    drop(first);
    assert!(Turn::take(&|| false).is_some());
}

#[test]
fn what_is_no_question_makes_room_for_one() {
    let _alone = crate::lock(&ALONE);
    let own = Turn::take(&|| false);
    assert!(own.is_some() && !others_wait());
    std::thread::scope(|scope| {
        let question = scope.spawn(|| Turn::take(&|| false).is_some());
        while !others_wait() {
            std::thread::yield_now();
        }
        drop(own);
        assert!(question.join().is_ok_and(|had| had));
    });
    wait_for_others();
    assert!(!others_wait());
}
