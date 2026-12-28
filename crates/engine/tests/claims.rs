//! In which window of an app a key of an agent's may go: each point of the rule by itself, and then thousands of random days against
//! the rule read out word for word.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::Duration;

use engine::claims::{ANOTHER, Agent, Asks, BEFORE, Claims, Cursor, DRAFT, InUse, NOTHING, THEIRS, UNKNOWN};
use engine::hands::Moment;

const A: Agent = Agent(1);
const B: Agent = Agent(2);

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

fn key(window: u64) -> Asks {
    Asks { window: InUse::Window(window), cursor: Cursor::Unknown, closes: false }
}

/// The agent came at 10 s, with windows 1 and 2 open.
fn came() -> Claims {
    let mut claims = Claims::default();
    claims.comes(A, at(10_000), || BTreeSet::from([1, 2]));
    claims
}

/// And used something in window 1 at 20 s.
fn used() -> Claims {
    let mut claims = came();
    claims.used(A, Some(1), at(20_000));
    claims
}

#[test]
fn nothing_goes_before_something_was_used() {
    assert_eq!(Claims::default().may(A, key(1)), Err(NOTHING), "it never came");
    assert_eq!(came().may(A, key(1)), Err(NOTHING));
    assert_eq!(used().may(A, key(1)), Ok(()));
}

#[test]
fn the_person_was_last_in_that_window() {
    for (theirs, says) in [(18_000, Ok(())), (18_001, Err(THEIRS)), (25_000, Err(THEIRS))] {
        for window in [Some(1), None] {
            let mut claims = used();
            claims.person(window, at(theirs));
            assert_eq!(claims.may(A, key(1)), says, "{window:?} at {theirs}");
            claims.used(A, Some(1), at(30_000));
            assert_eq!(claims.may(A, key(1)), Ok(()), "used again");
        }
    }
    let mut claims = used();
    claims.person(Some(2), at(25_000));
    assert_eq!(claims.may(A, key(1)), Ok(()), "they are in another one");
    assert_eq!(claims.may(A, key(2)), Err(THEIRS));
}

#[test]
fn an_earlier_window_only_if_the_person_stayed_away() {
    let mut claims = used();
    claims.used(A, Some(2), at(22_000));
    assert_eq!(claims.may(A, key(1)), Ok(()));
    claims.person(Some(3), at(23_000));
    assert_eq!(claims.may(A, key(1)), Err(ANOTHER));
    assert_eq!(claims.may(A, key(2)), Ok(()));
    // What they did before it came is no matter.
    let mut claims = came();
    claims.person(Some(3), at(9_000));
    claims.used(A, Some(1), at(20_000));
    claims.used(A, Some(2), at(22_000));
    assert_eq!(claims.may(A, key(1)), Ok(()));
}

#[test]
fn a_window_from_before_is_never_its_own_and_a_new_one_is() {
    let mut claims = used();
    assert_eq!(claims.may(A, key(2)), Err(ANOTHER));
    assert_eq!(claims.may(A, key(3)), Ok(()), "a dialog, whenever it came");
    claims.gone(2);
    assert_eq!(claims.may(A, key(2)), Ok(()), "another window with the old one's number");
    claims.person(Some(1), at(15_000));
    assert_eq!(claims.may(A, key(3)), Err(ANOTHER), "it can be the person's");
}

#[test]
fn closing_ends_the_claim() {
    let mut claims = used();
    assert_eq!(claims.may(A, Asks { closes: true, ..key(1) }), Ok(()));
    assert_eq!(claims.may(A, key(2)), Err(NOTHING));
    let mut claims = used();
    claims.closed(A);
    assert_eq!(claims.may(A, key(1)), Err(NOTHING));
    claims.used(A, Some(2), at(30_000));
    assert_eq!(claims.may(A, key(2)), Ok(()));
    claims.used(A, None, at(31_000));
    assert_eq!(claims.may(A, key(2)), Err(NOTHING), "used, and nobody knows where");
}

#[test]
fn an_app_it_started_takes_keys_but_none_into_a_text() {
    let mut started = Claims::default();
    started.opens(A, at(10_000), &BTreeSet::new());
    assert!(started.wants_cursor(A));
    for (cursor, says) in
        [(Cursor::Free, Ok(())), (Cursor::InText, Err(DRAFT)), (Cursor::Unknown, Err(DRAFT))]
    {
        assert_eq!(started.may(A, Asks { cursor, ..key(1) }), says, "{cursor:?}");
    }
    started.used(A, Some(1), at(12_000));
    assert!(!started.wants_cursor(A));
    assert_eq!(started.may(A, key(1)), Ok(()));
    // One that ran already: only what came by that.
    let mut opened = Claims::default();
    opened.opens(A, at(10_000), &BTreeSet::from([1]));
    let free = |window| Asks { cursor: Cursor::Free, ..key(window) };
    assert_eq!(opened.may(A, free(1)), Err(ANOTHER));
    assert_eq!(opened.may(A, free(2)), Ok(()));
}

#[test]
fn a_command_without_a_window_and_a_window_that_isnt_known() {
    let mut claims = used();
    assert_eq!(claims.may(A, Asks { window: InUse::Unknown, ..key(0) }), Err(UNKNOWN));
    let none = Asks { window: InUse::NoneOpen, ..key(0) };
    assert_eq!(claims.may(A, none), Ok(()));
    claims.person(Some(1), at(12_000));
    assert_eq!(claims.may(A, none), Err(ANOTHER));
}

#[test]
fn what_one_agent_used_isnt_anothers() {
    let mut claims = used();
    claims.comes(B, at(21_000), || BTreeSet::from([1, 2]));
    assert_eq!(claims.may(B, key(1)), Err(NOTHING));
    claims.used(B, Some(2), at(22_000));
    assert_eq!(claims.may(B, key(1)), Err(ANOTHER));
    assert_eq!(claims.may(A, key(1)), Ok(()));
}

#[test]
fn more_windows_and_agents_than_are_kept_are_never_let_through() {
    let mut claims = used();
    (100..200).for_each(|w| claims.person(Some(w), at(30_000)));
    (100..200).for_each(|w| assert!(claims.may(A, key(w)).is_err(), "{w}"));
    (100..200).for_each(|a| claims.comes(Agent(a), at(40_000 + a), BTreeSet::new));
    assert_eq!(claims.may(A, key(1)), Err(NOTHING));
}

/// What can happen. The windows in `Comes` and `Opens` are those that are open.
#[derive(Clone, Debug)]
enum Did {
    Comes(Agent, BTreeSet<u64>),
    Opens(Agent, BTreeSet<u64>),
    Used(Agent, Option<u64>),
    Person(Option<u64>),
    Closed(Agent),
    Key(Agent, Asks),
}

/// The seven points as they are written, by going through all that happened. No window's number is given twice here.
fn by_the_rule(day: &[(Moment, Did)], who: Agent, asks: Asks) -> bool {
    let is = |a: &Agent| *a == who;
    // (5) What came before the claim ended doesn't count.
    let ends = |did: &Did| match did {
        Did::Closed(a) | Did::Used(a, None) => is(a),
        // Only one that went is written down.
        Did::Key(a, k) => is(a) && k.closes,
        _ => false,
    };
    let from = day.iter().rposition(|(_, d)| ends(d)).map_or(0, |i| i + 1);
    let uses: Vec<(Moment, u64)> = day[from..]
        .iter()
        .filter_map(|(at, d)| match d {
            Did::Used(a, Some(w)) if is(a) => Some((*at, *w)),
            _ => None,
        })
        .collect();
    let began = day.iter().find(|(_, d)| matches!(d, Did::Comes(a, _) | Did::Opens(a, _) if is(a)));
    let Some((began, _)) = began else { return false };
    let opened = day[from..].iter().any(|(_, d)| matches!(d, Did::Opens(a, _) if is(a)));
    let person_since = |since: Moment, only: Option<u64>| {
        day.iter().any(|(at, d)| match d {
            Did::Person(w) => *at >= since && (only.is_none() || w.is_none() || *w == only),
            _ => false,
        })
    };
    // (3), (6)
    if uses.is_empty() && !opened {
        return false;
    }
    // (7)
    if uses.is_empty() && asks.cursor != Cursor::Free {
        return false;
    }
    let stayed_away = !person_since(*began, None);
    let window = match asks.window {
        InUse::Unknown => return false,
        InUse::NoneOpen => return stayed_away,
        InUse::Window(w) => w,
    };
    // (1)
    let mine = uses.iter().rev().find(|(_, w)| *w == window).map(|(at, _)| *at);
    let theirs = match mine {
        Some(mine) => day.iter().any(|(at, d)| {
            matches!(d, Did::Person(w) if w.is_none_or(|w| w == window)) && *at + BEFORE > mine
        }),
        None => person_since(at(0), Some(window)),
    };
    // (2)
    let last = uses.last().is_some_and(|(_, w)| *w == window);
    // (4)
    let first = day.iter().position(|(_, d)| matches!(d, Did::Comes(a, _) | Did::Opens(a, _) if is(a)));
    let old = day.iter().enumerate().any(|(i, (_, d))| match d {
        Did::Comes(a, open) => is(a) && Some(i) == first && open.contains(&window),
        Did::Opens(a, open) => is(a) && open.contains(&window),
        _ => false,
    });
    !theirs && (last || stayed_away) && !(old && mine.is_none())
}

#[test]
fn random_days_go_by_the_rule() {
    let (mut went, mut refused) = (0, 0);
    for seed in 1..=4_000_u64 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut any = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let (mut claims, mut day, mut now) = (Claims::default(), Vec::new(), 10_000);
        for _ in 0..30 {
            now += 1 + any(3_000);
            let who = if any(3) == 0 { B } else { A };
            let window = 1 + any(4);
            let open: BTreeSet<u64> = (1..=4).filter(|_| any(3) == 0).collect();
            let did = match any(12) {
                0 | 1 => Did::Comes(who, open),
                2 => Did::Opens(who, open),
                3 | 4 => Did::Used(who, (any(12) != 0).then_some(window)),
                5 => Did::Person((any(12) != 0).then_some(window)),
                6 if any(3) == 0 => Did::Closed(who),
                _ => {
                    let window = match any(12) {
                        0 => InUse::NoneOpen,
                        1 => InUse::Unknown,
                        _ => InUse::Window(window),
                    };
                    let cursor = [Cursor::Free, Cursor::InText, Cursor::Unknown][any(3) as usize];
                    Did::Key(who, Asks { window, cursor, closes: any(8) == 0 })
                }
            };
            match &did {
                Did::Comes(a, open) => claims.comes(*a, at(now), || open.clone()),
                Did::Opens(a, open) => claims.opens(*a, at(now), open),
                // A step that did something came to the app before.
                Did::Used(a, _)
                    if !day
                        .iter()
                        .any(|(_, d)| matches!(d, Did::Comes(b, _) | Did::Opens(b, _) if a == b)) =>
                {
                    continue;
                }
                Did::Used(a, w) => claims.used(*a, *w, at(now)),
                Did::Person(w) => claims.person(*w, at(now)),
                Did::Closed(a) => claims.closed(*a),
                Did::Key(a, asks) => {
                    let may = claims.may(*a, *asks);
                    let rule = by_the_rule(&day, *a, *asks);
                    assert_eq!(may.is_ok(), rule, "seed {seed}: {may:?} for {a:?} {asks:?} after {day:#?}");
                    *(if rule { &mut went } else { &mut refused }) += 1;
                    if !rule {
                        continue;
                    }
                }
            }
            day.push((at(now), did));
        }
    }
    println!("{went} went and {refused} were refused");
    assert!(went > 1_000 && refused > 1_000, "the days have too little of one: {went}, {refused}");
}
