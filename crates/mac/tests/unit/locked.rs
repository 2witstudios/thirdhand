use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

use super::*;

fn waits(time: Duration) {
    let end = clock::now() + time;
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// The slowest answer there was, during a lock.
const SLOWEST: Duration = Duration::from_millis(184);
/// More than a look mostly waits, and little enough that a slow machine has it in time for the first one.
const LATE: Duration = Duration::from_millis(60);
const _: () = assert!(LATE.as_millis() > SOON.as_millis() && FIRST.as_millis() > SLOWEST.as_millis());

#[test]
fn a_lock_is_known_soon() {
    static IS: AtomicBool = AtomicBool::new(false);
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    static SLOW: Keeps = Keeps::new(|| {
        let first = ASKED.fetch_add(1, SeqCst) == 0;
        let is = IS.load(SeqCst);
        waits(if first { LATE } else { SLOWEST });
        is
    });
    // The first look has nothing to go by, and waits for a slow answer too, though not for ever.
    let from = clock::now();
    assert!(!SLOW.lately());
    assert!(lock(&SLOW.known).said.is_some(), "the first look gave up");
    assert!(clock::now().since(from) < Duration::from_millis(400), "{:?}", clock::now().since(from));
    waits(Duration::from_millis(250));
    IS.store(true, SeqCst);
    let from = clock::now();
    while !SLOW.lately() {
        assert!(clock::now().since(from) < Duration::from_secs(3), "the lock was never known");
        waits(Duration::from_millis(10));
    }
    // Two answers of 184 ms and the time between them, and room for a slow machine.
    assert!(clock::now().since(from) < Duration::from_millis(900), "{:?}", clock::now().since(from));
}

/// The answer comes only once the looks are back, so a look that waited for it would never be. How fast the machine is doesn't matter: the
/// looks were timed before, and a machine that was some 30 ms late for each wait had none that counted (runs 52488502846 and 52491441164).
#[test]
fn nobody_waits_for_a_slow_answer() {
    static HELD: AtomicBool = AtomicBool::new(false);
    /// While an answer is held back.
    static OUT: AtomicBool = AtomicBool::new(false);
    static SLOW: Keeps = Keeps::new(|| {
        let end = clock::now() + Duration::from_secs(20);
        while HELD.load(SeqCst) && clock::now() < end {
            OUT.store(true, SeqCst);
            waits(Duration::from_millis(5));
        }
        OUT.store(false, SeqCst);
        false
    });
    assert!(!SLOW.lately());
    HELD.store(true, SeqCst);
    let from = clock::now();
    while !OUT.load(SeqCst) {
        assert!(clock::now().since(from) < Duration::from_secs(10), "it was never asked again");
        SLOW.lately();
        waits(Duration::from_millis(10));
    }
    // One with the last answer still good, if the machine is quick, and one with it too old for certain.
    for waited in [Duration::ZERO, HOLDS + SOON] {
        waits(waited);
        SLOW.lately();
        assert!(OUT.load(SeqCst), "a look waited for the answer");
    }
    HELD.store(false, SeqCst);
}

#[test]
fn nobody_is_asked_once_no_call_runs() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    static QUICK: Keeps = Keeps::new(|| ASKED.fetch_add(1, SeqCst) == usize::MAX);
    assert!(!QUICK.lately());
    waits(Duration::from_millis(2600));
    let asked = ASKED.load(SeqCst);
    assert!(asked > 1);
    waits(Duration::from_millis(400));
    assert_eq!(ASKED.load(SeqCst), asked);
    assert!(!lock(&QUICK.known).runs, "the thread outlives the last call");
    // The next call gets a new answer, not the old one.
    assert!(!QUICK.lately());
    assert!(ASKED.load(SeqCst) > asked);
}

/// Locked when it was last asked, hours ago perhaps, and unlocked since.
#[test]
fn an_old_answer_counts_no_more_even_if_the_new_one_is_slow() {
    static IS: AtomicBool = AtomicBool::new(true);
    static SLOW: Keeps = Keeps::new(|| {
        waits(LATE);
        IS.load(SeqCst)
    });
    assert!(SLOW.lately());
    IS.store(false, SeqCst);
    let end = clock::now() + Duration::from_secs(6);
    while lock(&SLOW.known).runs && clock::now() < end {
        waits(Duration::from_millis(50));
    }
    // As if nobody had wanted to know before the unlocking either.
    *lock(&SLOW.known) = Known { said: Some((Moment::default(), true)), wanted: None, runs: false };
    assert!(!SLOW.lately(), "the lock of before the unlocking counted");
}
