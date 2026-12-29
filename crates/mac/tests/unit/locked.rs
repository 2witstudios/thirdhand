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
fn a_lock_is_known_soon_and_nobody_waits_for_a_slow_answer() {
    static IS: AtomicBool = AtomicBool::new(false);
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    /// While an answer is waited for.
    static OUT: AtomicBool = AtomicBool::new(false);
    static SLOW: Keeps = Keeps::new(|| {
        let first = ASKED.fetch_add(1, SeqCst) == 0;
        let is = IS.load(SeqCst);
        OUT.store(true, SeqCst);
        waits(if first { LATE } else { SLOWEST });
        OUT.store(false, SeqCst);
        is
    });
    // The first look has nothing to go by, and waits for a slow answer too, though not for ever.
    let from = clock::now();
    assert!(!SLOW.lately());
    assert!(lock(&SLOW.known).said.is_some(), "the first look gave up");
    assert!(clock::now().since(from) < Duration::from_millis(400), "{:?}", clock::now().since(from));
    waits(Duration::from_millis(250));
    IS.store(true, SeqCst);
    let (from, mut looks, mut meanwhile) = (clock::now(), Vec::new(), false);
    loop {
        let began = clock::now();
        let is = SLOW.lately();
        let (took, out) = (clock::now().since(began), OUT.load(SeqCst));
        looks.push(took);
        meanwhile |= out && took < SOON;
        if is {
            break;
        }
        assert!(clock::now().since(from) < Duration::from_secs(3), "the lock was never known");
        waits(Duration::from_millis(10));
    }
    // Two answers of 184 ms and the time between them, and room for a slow machine.
    assert!(clock::now().since(from) < Duration::from_millis(900), "{:?}", clock::now().since(from));
    // One came back soon, with an answer still out. How long the slowest took says less: a machine was late for two of them (112 ms, run
    // 52468686231).
    assert!(meanwhile, "every look waited for the answer: {looks:?}");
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
