//! In which window of an app a key of an agent's may go: each point of the rule by itself, and then thousands of random days against
//! the rule read out word for word.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use engine::claims::{Agent, BEFORE, Claim, Cursor, DRAFT, ELSEWHERE, InUse, THEIRS, UNTOLD};
use engine::hands::Moment;

const A: Agent = Agent(1);
const B: Agent = Agent(2);

/// A key or a menu's command that is about to go.
#[derive(Clone, Copy, Debug)]
struct Asks {
    window: InUse,
    cursor: Cursor,
    closes: bool,
}

/// What a platform keeps for one run of an app.
#[derive(Default)]
struct Claims {
    agents: BTreeMap<Agent, Claim>,
    person: Vec<(Option<u64>, Moment)>,
}

impl Claims {
    fn comes(&mut self, agent: Agent, at: Moment, open: impl FnOnce() -> BTreeSet<u64>) {
        self.agents.entry(agent).or_insert_with(|| Claim::new(at, open()));
    }

    fn opens(&mut self, agent: Agent, at: Moment, open: &BTreeSet<u64>) {
        self.comes(agent, at, BTreeSet::new);
        self.agents.get_mut(&agent).unwrap().opens(open.clone());
    }

    fn used(&mut self, agent: Agent, window: Option<u64>, at: Moment) {
        self.agents.get_mut(&agent).unwrap().used(window, at);
    }

    fn closed(&mut self, agent: Agent) {
        self.agents.get_mut(&agent).into_iter().for_each(Claim::closed);
    }

    fn person(&mut self, window: Option<u64>, at: Moment) {
        self.person.push((window, at));
    }

    /// Their use of it is no longer in any window, but still one of the app.
    fn gone(&mut self, window: u64) {
        let open = (0..300).filter(|w| *w != window).collect();
        self.agents.values_mut().for_each(|c| c.now(&open));
        self.person.iter_mut().filter(|(w, _)| *w == Some(window)).for_each(|(w, _)| *w = Some(u64::MAX));
    }

    fn wants_cursor(&self, agent: Agent, window: u64) -> bool {
        self.agents[&agent].wants_cursor(window)
    }

    fn may(&mut self, agent: Agent, asks: Asks) -> Result<(), &'static str> {
        let person = |window: Option<u64>, since| {
            let there = |w: &Option<u64>| window.is_none() || w.is_none() || *w == window;
            self.person.iter().any(|(w, at)| there(w) && *at > since)
        };
        let never = Claim::new(at(0), BTreeSet::new());
        self.agents.get(&agent).unwrap_or(&never).may(asks.window, asks.cursor, person)?;
        if asks.closes && asks.window != InUse::NoneOpen {
            self.closed(agent);
        }
        Ok(())
    }
}

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

fn key(window: u64) -> Asks {
    Asks { window: InUse::Window(window), cursor: Cursor::Unknown, closes: false }
}

fn free(window: u64) -> Asks {
    Asks { cursor: Cursor::Free, ..key(window) }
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
    assert_eq!(Claims::default().may(A, key(1)), Err(ELSEWHERE), "it never came");
    assert_eq!(came().may(A, key(1)), Err(ELSEWHERE));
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
    assert_eq!(claims.may(A, key(1)), Err(ELSEWHERE));
    assert_eq!(claims.may(A, key(2)), Ok(()));
    // What they did before it came is no matter.
    let mut claims = came();
    claims.person(Some(3), at(8_000));
    claims.used(A, Some(1), at(20_000));
    claims.used(A, Some(2), at(22_000));
    assert_eq!(claims.may(A, key(1)), Ok(()));
}

#[test]
fn a_window_they_opened_just_before_it_came_is_theirs() {
    for (theirs, says) in [(8_000, Ok(())), (8_001, Err(ELSEWHERE)), (9_500, Err(ELSEWHERE))] {
        let mut claims = came();
        // Their Ctrl+N in window 2. The new one comes up only later.
        claims.person(Some(2), at(theirs));
        claims.used(A, Some(1), at(20_000));
        assert_eq!(claims.may(A, free(3)), says, "at {theirs}");
    }
}

#[test]
fn a_new_window_takes_a_key_only_if_the_cursor_is_in_no_text() {
    let mut claims = used();
    assert_eq!(claims.may(A, free(2)), Err(ELSEWHERE), "from before it");
    // A dialog, whenever it came, or their file that they opened from another app.
    assert!(claims.wants_cursor(A, 3) && !claims.wants_cursor(A, 1));
    for (cursor, says) in
        [(Cursor::Free, Ok(())), (Cursor::InText, Err(DRAFT)), (Cursor::Unknown, Err(DRAFT))]
    {
        assert_eq!(claims.may(A, Asks { cursor, ..key(3) }), says, "{cursor:?}");
    }
    claims.gone(2);
    assert_eq!(claims.may(A, free(2)), Ok(()), "another window with the old one's number");
    claims.person(Some(1), at(15_000));
    assert_eq!(claims.may(A, free(3)), Err(ELSEWHERE), "it can be the person's");
}

#[test]
fn a_window_that_is_gone_leaves_nothing_to_its_number() {
    let mut claims = used();
    claims.used(A, Some(3), at(22_000));
    claims.gone(3);
    assert_eq!(claims.may(A, key(3)), Err(DRAFT));
    claims.person(Some(4), at(23_000));
    assert_eq!(claims.may(A, key(1)), Ok(()), "the one before is the last one again");
}

#[test]
fn closing_ends_the_claim() {
    let mut claims = used();
    assert_eq!(claims.may(A, Asks { closes: true, ..key(1) }), Ok(()));
    assert_eq!(claims.may(A, key(2)), Err(ELSEWHERE));
    let mut claims = used();
    claims.closed(A);
    assert_eq!(claims.may(A, key(1)), Err(ELSEWHERE));
    claims.used(A, Some(2), at(30_000));
    assert_eq!(claims.may(A, key(2)), Ok(()));
    claims.used(A, None, at(31_000));
    assert_eq!(claims.may(A, key(2)), Err(ELSEWHERE), "used, and nobody knows where");
}

#[test]
fn an_app_it_started_takes_keys_but_none_into_a_text() {
    let mut started = Claims::default();
    started.opens(A, at(10_000), &BTreeSet::new());
    assert!(started.wants_cursor(A, 1));
    for (cursor, says) in
        [(Cursor::Free, Ok(())), (Cursor::InText, Err(DRAFT)), (Cursor::Unknown, Err(DRAFT))]
    {
        assert_eq!(started.may(A, Asks { cursor, ..key(1) }), says, "{cursor:?}");
    }
    started.used(A, Some(1), at(12_000));
    assert!(!started.wants_cursor(A, 1));
    assert_eq!(started.may(A, key(1)), Ok(()));
    // One that ran already: only what came by that.
    let mut opened = Claims::default();
    opened.opens(A, at(10_000), &BTreeSet::from([1]));
    assert_eq!(opened.may(A, free(1)), Err(ELSEWHERE));
    assert_eq!(opened.may(A, free(2)), Ok(()));
}

#[test]
fn a_dialog_that_was_shut_and_is_shown_again_belongs_to_who_opened_it() {
    // 2 is a dialog that came by our click. We used something in it, and that shut it. The app keeps it, with its number.
    let mut claims = Claims::default();
    claims.comes(A, at(10_000), || BTreeSet::from([1]));
    claims.used(A, Some(1), at(10_000));
    claims.used(A, Some(2), at(20_000));
    assert_eq!(claims.may(A, key(2)), Ok(()));
    claims.agents.values_mut().for_each(|c| c.shut(2));
    // We opened it again, and the person did nothing here: only a text in it is in the way.
    assert_eq!([free(2), key(2)].map(|k| claims.may(A, k)), [Ok(()), Err(DRAFT)]);
    claims.person(Some(1), at(25_000)); // They did, by a click in the other window.
    assert_eq!(claims.may(A, free(2)), Err(ELSEWHERE));
    assert_eq!(claims.may(A, key(1)), Err(THEIRS));
}

#[test]
fn a_command_without_a_window_and_a_window_that_isnt_known() {
    let mut claims = used();
    assert_eq!(claims.may(A, Asks { window: InUse::Unknown, ..key(0) }), Err(UNTOLD));
    let none = Asks { window: InUse::NoneOpen, ..key(0) };
    claims.person(Some(1), at(25_000));
    claims.closed(A);
    assert_eq!(claims.may(A, none), Ok(()), "there is nothing of theirs to hit, whoever was there");
}

#[test]
fn what_one_agent_used_isnt_anothers() {
    let mut claims = used();
    claims.comes(B, at(21_000), || BTreeSet::from([1, 2]));
    assert_eq!(claims.may(B, key(1)), Err(ELSEWHERE));
    claims.used(B, Some(2), at(22_000));
    assert_eq!(claims.may(B, key(1)), Err(ELSEWHERE));
    assert_eq!(claims.may(A, key(1)), Ok(()));
}

/// What can happen. The windows in `Comes` and `Opens` are those that are open.
#[derive(Clone, Debug)]
enum Did {
    Comes(Agent, BTreeSet<u64>),
    Opens(Agent, BTreeSet<u64>),
    Used(Agent, Option<u64>),
    Person(Option<u64>),
    Closed(Agent),
    /// The window isn't shown for now.
    Shut(u64),
    /// The window is no more, and the next one can have its number.
    Gone(u64),
    Key(Agent, Asks),
}

/// The seven points as they are written, by going through all that happened.
fn by_the_rule(day: &[(Moment, Did)], who: Agent, asks: Asks) -> bool {
    let window = match asks.window {
        // Nothing of the person's can be hit.
        InUse::NoneOpen => return true,
        InUse::Unknown => return false,
        InUse::Window(w) => w,
    };
    let is = |a: &Agent| *a == who;
    // Whether this window is still the one that had the number then.
    let stays = |i: usize, w: u64| !day[i..].iter().any(|(_, d)| matches!(d, Did::Gone(g) if *g == w));
    let shown = |i: usize, w: u64| !day[i..].iter().any(|(_, d)| matches!(d, Did::Shut(g) if *g == w));
    // (5) What came before the claim ended doesn't count.
    let ends = |did: &Did| match did {
        Did::Closed(a) | Did::Used(a, None) => is(a),
        // Only one that went is written down.
        Did::Key(a, k) => is(a) && k.closes && k.window != InUse::NoneOpen,
        _ => false,
    };
    let from = day.iter().rposition(|(_, d)| ends(d)).map_or(0, |i| i + 1);
    let events = || day.iter().enumerate();
    let uses: Vec<(Moment, u64)> = events()
        .skip(from)
        .filter_map(|(i, (at, d))| match d {
            Did::Used(a, Some(w)) if is(a) && stays(i, *w) && shown(i, *w) => Some((*at, *w)),
            _ => None,
        })
        .collect();
    let first = day.iter().position(|(_, d)| matches!(d, Did::Comes(a, _) | Did::Opens(a, _) if is(a)));
    let Some(first) = first else { return false };
    // (3), (6)
    if uses.is_empty() && !day[from..].iter().any(|(_, d)| matches!(d, Did::Opens(a, _) if is(a))) {
        return false;
    }
    let mine = uses.iter().rev().find(|(_, w)| *w == window).map(|(at, _)| *at);
    // (1) From 2 s before the step on.
    let theirs = events().any(|(i, (at, d))| {
        let there = match d {
            Did::Person(Some(w)) => *w == window && stays(i, *w),
            // If it was before the agent came, it can't have been in a window that came up since.
            Did::Person(None) => mine.is_some() || *at + BEFORE > day[first].0,
            _ => false,
        };
        there && mine.is_none_or(|mine| *at + BEFORE > mine)
    });
    // (2) From 2 s before it came on.
    let began = day[first].0;
    let stayed_away = !day.iter().any(|(at, d)| matches!(d, Did::Person(_)) && *at + BEFORE > began);
    let last = uses.last().is_some_and(|(_, w)| *w == window);
    // (4)
    let old = events().any(|(i, (_, d))| match d {
        Did::Comes(a, open) => is(a) && i == first && open.contains(&window) && stays(i, window),
        Did::Opens(a, open) => is(a) && open.contains(&window) && stays(i, window),
        _ => false,
    });
    // (7)
    let draft = mine.is_none() && asks.cursor != Cursor::Free;
    !theirs && (last || stayed_away) && !(old && mine.is_none()) && !draft
}

#[test]
fn random_days_go_by_the_rule() {
    let (mut went, mut refused) = (0, 0);
    for seed in 1..=6_000_u64 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut any = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let mut open: BTreeSet<u64> = (1..=5).filter(|_| any(2) == 0).collect();
        let (mut claims, mut day, mut now) = (Claims::default(), Vec::new(), 10_000);
        for _ in 0..30 {
            now += 1 + any(3_000);
            let who = if any(3) == 0 { B } else { A };
            let window = 1 + any(5);
            // One comes up, whoever opened it.
            if !open.contains(&window) {
                if any(2) == 0 {
                    open.insert(window);
                }
                continue;
            }
            let did = match any(12) {
                0 | 1 => Did::Comes(who, open.clone()),
                2 => Did::Opens(who, open.clone()),
                3 | 4 => Did::Used(who, (any(12) != 0).then_some(window)),
                5 => Did::Person((any(12) != 0).then_some(window)),
                6 => match any(4) {
                    0 => Did::Closed(who),
                    1 => Did::Shut(window),
                    _ => Did::Gone(window),
                },
                _ => {
                    let window = match any(12) {
                        0 => InUse::NoneOpen,
                        1 => InUse::Unknown,
                        _ => InUse::Window(window),
                    };
                    let cursor =
                        [Cursor::Free, Cursor::Free, Cursor::InText, Cursor::Unknown][any(4) as usize];
                    Did::Key(who, Asks { window, cursor, closes: any(8) == 0 })
                }
            };
            let came =
                |who| day.iter().any(|(_, d)| matches!(d, Did::Comes(a, _) | Did::Opens(a, _) if *a == who));
            match &did {
                Did::Comes(a, open) => claims.comes(*a, at(now), || open.clone()),
                Did::Opens(a, open) => claims.opens(*a, at(now), open),
                // A step that did something came to the app before.
                Did::Used(a, _) if !came(*a) => continue,
                Did::Used(a, w) => claims.used(*a, *w, at(now)),
                Did::Person(w) => claims.person(*w, at(now)),
                Did::Closed(a) => claims.closed(*a),
                Did::Shut(w) => claims.agents.values_mut().for_each(|c| c.shut(*w)),
                Did::Gone(w) => {
                    open.remove(w);
                    claims.gone(*w);
                }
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
