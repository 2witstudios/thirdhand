use super::*;

const PAGE_A: isize = 11;
const PAGE_B: isize = 12;
const WINDOW: isize = 5;

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(1_000_000 + ms))
}

fn tab(n: i32) -> Option<Key> {
    Some((vec![n], 0))
}

/// Drawn, hidden for however short a time, and drawn again: that is as if it had only just come.
#[test]
fn the_time_begins_anew_after_each_break() {
    let mut h = Heard::default();
    assert_eq!(h.since(PAGE_A, true, at(0)), Some(at(0)), "seen for the first time");
    assert_eq!(h.since(PAGE_A, true, at(2_000)), Some(at(0)));
    assert_eq!(h.since(PAGE_A, false, at(2_100)), None);
    assert_eq!(h.since(PAGE_A, true, at(2_200)), Some(at(2_200)));
    // Only the system saw this break.
    h.pages.get_mut(&PAGE_A).unwrap().gone = Some(at(4_000));
    assert_eq!(h.since(PAGE_A, true, at(4_100)), Some(at(4_100)));
    h.anew = at(9_000);
    assert_eq!(h.since(PAGE_A, true, at(9_100)), Some(at(9_000)), "the display was off, or the PC locked");
}

/// Page A was in sight from 0 on, and B comes at 5,000.
fn turned(gone: Option<u64>, before: Option<Key>, after: Option<Key>) -> Moment {
    let mut h = Heard::default();
    h.since(PAGE_A, true, at(0));
    assert!(!h.shows(WINDOW, PAGE_A, before), "there is nothing before it");
    h.pages.get_mut(&PAGE_A).unwrap().gone = gone.map(at);
    h.since(PAGE_B, true, at(5_000));
    h.shows(WINDOW, PAGE_B, after);
    h.since(PAGE_B, true, at(5_001)).unwrap()
}

#[test]
fn a_link_in_the_same_tab_does_not_begin_it_and_another_tab_does() {
    for gone in [4_950, 5_000, 5_080] {
        assert_eq!(turned(Some(gone), tab(1), tab(1)), at(0), "gone at {gone}");
        assert_eq!(turned(Some(gone), tab(1), tab(2)), at(5_000), "another tab");
    }
    // It was hidden before, is there still, or what the tabs are can't be told.
    assert_eq!(turned(Some(4_000), tab(1), tab(1)), at(5_000));
    assert_eq!(turned(None, tab(1), tab(1)), at(5_000));
    assert_eq!(turned(Some(5_000), None, tab(1)), at(5_000));
    assert_eq!(turned(Some(5_000), tab(1), None), at(5_000));
}

/// All that is known of a real window: it isn't told before its time, and nothing carries over from when nobody listened.
#[test]
fn a_page_counts_only_after_its_time() {
    // Any window that is shown will do.
    let window = desk::shell();
    let (pid, shown) = (desk::process_of(window), Moment(Duration::from_secs(3600)));
    let put = || {
        heard(|h| {
            h.anew = Moment::default();
            h.pages.insert(window, Shown { since: shown, gone: None });
        })
    };
    listens(pid, true);
    put();
    assert!(!told(window, shown) && !told(window, shown + LONG / 2));
    assert!(told(window, shown + LONG));
    listens(pid, false);
    put();
    assert!(!told(window, shown + LONG * 9), "nobody listened");
    listens(pid, true);
    assert!(!told(window, clock::now()), "what was heard before is forgotten");
    assert!(young(window) && !ripe(pid, &[window], clock::now()), "it is to be waited for");
    assert!(ripe(pid, &[], clock::now()) && ripe(pid, &[0], clock::now()), "one that is gone is not");
    listens(pid, false);
}

#[test]
fn others_wait_only_once_for_a_page_that_stays_away() {
    assert!(misses(-77) && !misses(-77) && misses(-78));
}

/// Our own word is heard after all that came before it, from several threads at once, and another program's word is none of ours.
#[test]
fn our_own_word_is_heard() {
    // Another test may have begun it a moment ago, and it doesn't listen yet. In the program it is begun before all else.
    ears::start();
    assert!((0..5).any(|_| caught_up()));
    let all: Vec<_> = (0..4).map(|_| std::thread::spawn(|| (0..20).all(|_| caught_up()))).collect();
    assert!(all.into_iter().all(|t| t.join().unwrap()));
    lock(&AWAITED).push(-5);
    word(std::process::id() as i32 + 1, -5);
    assert!(lock(&AWAITED).contains(&-5));
    word(std::process::id() as i32, -5);
    assert!(!lock(&AWAITED).contains(&-5));
}
