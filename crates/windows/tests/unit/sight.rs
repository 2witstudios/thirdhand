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

/// What fills in sight is new. What was there already, or came while it was hidden or the display was off, can be old.
#[test]
fn a_page_that_fills_in_sight_needs_no_wait() {
    let new = |all: &[(&str, u64)]| {
        let mut h = Heard::default();
        for (what, when) in all {
            match *what {
                "empty" => h.looked(PAGE_A, true, at(*when)),
                "full" => h.looked(PAGE_A, false, at(*when)),
                "frame" => h.framed(PAGE_A),
                "goes" => h.goes(PAGE_A, at(*when)),
                "comes" => h.comes(PAGE_A, at(*when)),
                "all goes" => h.anew = at(*when),
                _ => drop(h.since(PAGE_A, true, at(*when))),
            }
        }
        h.filled(PAGE_A, at(100))
    };
    assert!(new(&[("comes", 0), ("empty", 1), ("full", 9)]));
    assert!(new(&[("seen", 0), ("empty", 1), ("empty", 5), ("full", 9), ("full", 10)]));
    assert!(!new(&[("comes", 0), ("full", 9)]), "it was never empty");
    assert!(!new(&[("comes", 0), ("empty", 1), ("full", 9), ("frame", 9)]), "a frame has news of its own");
    assert!(!new(&[("comes", 0), ("frame", 0), ("empty", 1), ("full", 9)]), "also if it was there before");
    assert!(new(&[("comes", 0), ("frame", 1), ("comes", 2), ("empty", 3), ("full", 9)]), "it came anew");
    assert!(!new(&[("comes", 0), ("empty", 1)]), "it still is");
    assert!(!new(&[("empty", 1), ("comes", 2), ("full", 9)]), "empty before it came");
    assert!(!new(&[("comes", 0), ("empty", 1), ("goes", 3), ("comes", 4), ("full", 9)]), "hidden meanwhile");
    assert!(
        !new(&[("comes", 0), ("empty", 1), ("goes", 3), ("seen", 4), ("full", 9)]),
        "hidden, and only seen again"
    );
    assert!(!new(&[("comes", 0), ("empty", 1), ("full", 2), ("goes", 3), ("comes", 4)]), "hidden since");
    assert!(!new(&[("comes", 0), ("empty", 1), ("all goes", 3), ("full", 9)]), "the display was off");
    assert!(!new(&[("comes", 0), ("empty", 1), ("full", 9), ("all goes", 20)]), "and later");
    assert!(!new(&[("comes", 0), ("empty", 150), ("full", 160)]), "after what is asked about");
}

/// Page A was in sight from 0 on and went, and B, made just before, comes at 5,000.
fn turned(gone: Option<u64>, before: Option<Key>, after: Option<Key>) -> Moment {
    let mut h = Heard::default();
    h.since(PAGE_A, true, at(0));
    assert!(!h.shows(WINDOW, PAGE_A, before), "there is nothing before it");
    h.made(PAGE_B, at(gone.unwrap_or(5_000) - 20));
    if let Some(gone) = gone {
        h.goes(PAGE_A, at(gone));
    }
    h.comes(PAGE_B, at(5_000));
    h.shows(WINDOW, PAGE_B, after);
    h.since(PAGE_B, true, at(5_001)).unwrap()
}

#[test]
fn a_link_in_the_same_tab_does_not_begin_it_and_another_tab_does() {
    for gone in [4_950, 5_000] {
        assert_eq!(turned(Some(gone), tab(1), tab(1)), at(0), "gone at {gone}");
        assert_eq!(turned(Some(gone), tab(1), tab(2)), at(5_000), "another tab");
    }
    // It was hidden before, is there still, or what the tabs are can't be told.
    assert_eq!(turned(Some(4_000), tab(1), tab(1)), at(5_000));
    assert_eq!(turned(None, tab(1), tab(1)), at(5_000));
    assert_eq!(turned(Some(5_000), None, tab(1)), at(5_000));
    assert_eq!(turned(Some(5_000), tab(1), None), at(5_000));
}

/// Whether B, which came as A went, took over A's time. `before` is what happened to B until then, and `after` what else does.
fn takes_over(before: &[(&str, u64)], gone: u64, after: &[(&str, u64)]) -> bool {
    let mut h = Heard::default();
    h.since(PAGE_A, true, at(0));
    h.shows(WINDOW, PAGE_A, tab(1));
    let told = |h: &mut Heard, (what, when): &(&str, u64)| match *what {
        "made" => h.made(PAGE_B, at(*when)),
        "comes" => h.comes(PAGE_B, at(*when)),
        "goes" => h.goes(PAGE_B, at(*when)),
        "ends" => h.ends(PAGE_B, at(*when)),
        "another made" => h.made(PAGE_B + 1, at(*when)),
        _ => drop(h.since(PAGE_B, *what == "seen drawn", at(*when))),
    };
    before.iter().for_each(|b| told(&mut h, b));
    h.goes(PAGE_A, at(gone));
    after.iter().for_each(|a| told(&mut h, a));
    h.shows(WINDOW, PAGE_B, tab(1))
}

/// A page that is kept for Back was hidden, and comes back in the same tab just as another goes. So does one made ready ahead.
#[test]
fn only_a_page_that_is_new_goes_on_with_the_time_of_the_last_one() {
    let link = |made| takes_over(&[("made", made)], 100_000, &[("comes", 100_004)]);
    assert!(link(99_991) && link(99_963) && link(99_950), "a link");
    assert!(!link(99_949) && !link(99_500), "made ready ahead");
    assert!(
        !takes_over(&[("made", 99_990), ("ends", 99_991)], 100_000, &[("comes", 100_001)]),
        "its number again"
    );
    assert!(
        !takes_over(&[("another made", 99_970), ("made", 99_990)], 100_000, &[("comes", 100_001)]),
        "two"
    );
    // Hidden once is hidden, for however short a time.
    assert!(!takes_over(
        &[("made", 99_960), ("comes", 99_961), ("goes", 99_990)],
        100_000,
        &[("comes", 100_001)]
    ));
    assert!(
        !takes_over(&[("made", 10), ("comes", 11), ("goes", 5_000)], 100_000, &[("comes", 100_001)]),
        "Back"
    );
    assert!(!takes_over(
        &[("made", 50_000), ("comes", 50_001), ("goes", 60_000)],
        100_000,
        &[("comes", 100_001)]
    ));
    assert!(
        !takes_over(&[("made", 99_990)], 100_000, &[("comes", 100_101)]),
        "it came later, and not by that"
    );
    assert!(
        !takes_over(&[], 100_000, &[("made", 100_001), ("comes", 100_002)]),
        "no browser makes it so late"
    );
    assert!(!takes_over(&[("made", 10)], 100_000, &[("comes", 100_001)]), "long ago, so it is forgotten");
    assert!(!takes_over(&[], 100_000, &[("comes", 100_001)]), "nobody heard it being made");
    assert!(!takes_over(&[], 100_000, &[("seen drawn", 100_001)]));
    // The news that it was made comes late: another look has already seen that the last page is gone.
    assert!(takes_over(&[], 100_000, &[("made", 99_990), ("comes", 100_001)]));
    assert!(!takes_over(
        &[("made", 99_990)],
        100_000,
        &[("comes", 100_002), ("goes", 100_003), ("comes", 100_004)]
    ));
}

/// The last page had only just come itself: the time goes on, and isn't given.
#[test]
fn a_link_from_a_young_page_leads_to_one_as_young() {
    let mut h = Heard::default();
    h.since(PAGE_A, true, at(4_000));
    h.shows(WINDOW, PAGE_A, tab(1));
    h.made(PAGE_B, at(4_990));
    h.goes(PAGE_A, at(5_000));
    h.comes(PAGE_B, at(5_002));
    assert!(h.shows(WINDOW, PAGE_B, tab(1)));
    assert_eq!(h.since(PAGE_B, true, at(5_010)), Some(at(4_000)));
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
            h.pages.insert(window, Shown::at(shown, None, None, false));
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

/// Our own word is heard after all that came before it, from several threads at once. One that another program raises in our name ends no
/// wait, as it can't know the numbers.
#[test]
fn our_own_word_is_heard() {
    // Another test may have begun it a moment ago, and it doesn't listen yet. In the program it is begun before all else.
    ears::start();
    assert!((0..5).any(|_| caught_up()));
    let all: Vec<_> = (0..4).map(|_| std::thread::spawn(|| (0..20).all(|_| caught_up()))).collect();
    assert!(all.into_iter().all(|t| t.join().unwrap()));
    lock(&AWAITED).push((-5, 7));
    let us = std::process::id() as i32;
    for (one, other) in [(us, -5), (us, 7), (-5, 8), (0, 0), (7, -5)] {
        word(one, other);
    }
    assert!(lock(&AWAITED).contains(&(-5, 7)));
    word(-5, 7);
    assert!(!lock(&AWAITED).contains(&(-5, 7)));
}
