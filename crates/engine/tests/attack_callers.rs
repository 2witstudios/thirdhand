//! What a review tried on "Allow until it closes": the ways in which a yes could outlive its end, drawn at random against
//! three sentences of `docs/questions.md` §2, and a stop while a call is running.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::{AT_MOST, Caller};
use hands::fake::apps;
use serde_json::{Value, json};

struct Says(Said, Mutex<Vec<Question>>);

impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn says(said: Said) -> Says {
    Says(said, Mutex::default())
}

/// The `n`th connection of a program that always calls itself the same.
fn program(n: usize) -> Caller {
    Caller {
        name: "Notes".into(),
        job: Some(format!("connection {n}")),
        until_closed: true,
        ..Caller::default()
    }
}

fn import(times: usize) -> Value {
    vec![json!({"do": "click", "target": "Import"}); times].into()
}

fn asked(desk: &Desk, caller: Caller, said: Said) -> usize {
    let person = says(said);
    let out = desk.engine.act(&Call { caller, person: &person, cancelled: &|| false }, "Form", &import(1));
    let count = person.1.into_inner().unwrap().len();
    assert_eq!(out.failed, count > 0 && matches!(said, Said::No), "{}", out.text);
    count
}

/// What the page says of one connection: until when its yes holds, by the clock on the wall.
#[derive(Clone, Copy, Default)]
struct Yes {
    until: Option<i64>,
    /// It slept since this connection last called.
    slept: bool,
    /// The clock was set back since then. Where it slept as well, the test below says what is wrong, and here either
    /// answer will do.
    back: bool,
}

/// Time that goes by, sleep, a clock set forward and back, stops, and three connections that take turns. A yes is asked
/// for again exactly when it has ended.
#[test]
fn a_yes_ends_when_the_page_says_and_not_before() {
    let mut chance: u64 = 0x5eed_0052;
    let mut below = |n: u64| {
        chance ^= chance << 13;
        chance ^= chance >> 7;
        chance ^= chance << 17;
        (chance >> 11) % n
    };
    let (mut questions, mut free) = (0, 0);
    for run in 0..100 {
        let desk = Desk::new(vec![apps::form(1)]);
        let mut yes = [Yes::default(); 3];
        let mut told = Vec::new();
        for _ in 0..25 {
            let day = AT_MOST;
            match below(12) {
                // While it is awake, both clocks go on.
                0..3 => {
                    let gone = [30, 60 * 60, day / 2, day - 1, day][below(5) as usize];
                    desk.fake.pass(Duration::from_secs(gone));
                    told.push(format!("{gone} s go by"));
                }
                3..5 => {
                    let gone = [60 * 60, day / 2, day][below(3) as usize] as i64;
                    desk.fake.world().date += gone;
                    yes.iter_mut().for_each(|y| y.slept = true);
                    told.push(format!("sleeps {gone} s, or the clock is set forward"));
                }
                5 => {
                    let back = [5 * 60, 60 * 60, day / 2][below(3) as usize] as i64;
                    // Not before the beginning of the time of this desktop, where its clock would stand still.
                    if hands::Hands::date(&*desk.fake) as i64 > back {
                        desk.fake.world().date -= back;
                        yes.iter_mut().for_each(|y| y.back = true);
                        told.push(format!("the clock is set back by {back} s"));
                    }
                }
                6 => {
                    desk.engine.stop(true);
                    desk.engine.stop(false);
                    yes = [Yes::default(); 3];
                    told.push("stop".into());
                }
                _ => {
                    let n = below(3) as usize;
                    let date = hands::Hands::date(&*desk.fake) as i64;
                    let holds = !yes[n].back && yes[n].until.is_some_and(|end| date + 5 < end);
                    // A moment on either side of the end is no matter: the call itself takes time.
                    let near = yes[n].until.is_some_and(|end| (date - end).abs() <= 5);
                    let count = asked(&desk, program(n), Said::Job);
                    told.push(format!("connection {n} asks {count}"));
                    if !(near || yes[n].back && yes[n].slept) {
                        assert_eq!(count, if holds { 0 } else { 2 }, "run {run}: {told:#?}");
                    }
                    if count > 0 {
                        yes[n] = Yes { until: Some(date + AT_MOST as i64), ..Yes::default() };
                        questions += 1;
                    } else {
                        (yes[n].slept, yes[n].back) = (false, false);
                        free += 1;
                    }
                }
            }
        }
    }
    assert!(questions > 300 && free > 200, "{questions} asked, {free} not");
}

/// "If that clock was set back, the yes has ended", also where the computer slept before that. The clock that is never
/// set stood still, so the sleep hides it, and the yes lasts longer than 12 hours by as much as it was set back.
#[test]
fn a_yes_ends_when_the_clock_is_set_back_after_a_sleep() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.fake.pass(Duration::from_secs(AT_MOST));
    assert_eq!(asked(&desk, program(1), Said::Job), 2);
    let hour = 60 * 60;
    desk.fake.world().date += 11 * hour;
    desk.fake.world().date -= 10 * hour;
    // 11 hours went by, and then 10 more: 21 since the yes.
    desk.fake.pass(Duration::from_secs(10 * hour as u64));
    assert_eq!(asked(&desk, program(1), Said::No), 1, "21 hours after the yes");
}

/// The person stops everything while the question is open, and the yes comes all the same: it is kept for nobody.
#[test]
fn a_yes_that_comes_after_the_stop_is_not_kept() {
    struct Stops<'a>(&'a Desk);
    impl Ask for Stops<'_> {
        fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
            self.0.engine.stop(true);
            self.0.engine.stop(false);
            Said::Job
        }
    }
    let desk = Desk::new(vec![apps::form(1)]);
    let person = Stops(&desk);
    let call = Call { caller: program(1), person: &person, cancelled: &|| false };
    desk.engine.act(&call, "Form", &import(1));
    assert_eq!(asked(&desk, program(1), Said::Job), 2);
}

/// "The person's stop ends every yes of this kind, wherever it was said, also one from a call that is still running." So
/// the rest of that call has to ask, even if the person let agents go on before it noticed the stop.
#[test]
fn a_running_call_does_not_go_on_with_a_yes_that_a_stop_ended() {
    let mut on = Vec::new();
    for earlier in [true, false] {
        let desk = Desk::new(vec![apps::form(1)]);
        if earlier {
            assert_eq!(asked(&desk, program(1), Said::Job), 2);
        }
        let before = desk.record().len();
        let (person, looks) = (says(Said::Job), AtomicU64::new(0));
        // Between the first click and the second.
        let cancelled = || {
            if desk.record().len() == before + 1 && looks.fetch_add(1, Ordering::SeqCst) == 0 {
                desk.engine.stop(true);
                desk.engine.stop(false);
            }
            false
        };
        let call = Call { caller: program(1), person: &person, cancelled: &cancelled };
        let out = desk.engine.act(&call, "Form", &import(2));
        assert!(looks.load(Ordering::SeqCst) > 0, "{}", out.text);
        let after = person.1.lock().unwrap().len() - if earlier { 0 } else { 2 };
        if after == 0 && desk.record().len() > before + 1 {
            on.push(if earlier { "the yes of an earlier call" } else { "the yes of this call" });
        }
    }
    assert!(on.is_empty(), "went on with {on:?}");
}

/// The clock is set back, or the 12 hours end, while a call is running: what is done after that asks.
#[test]
fn a_running_call_does_not_go_on_with_a_yes_that_time_ended() {
    let mut on = Vec::new();
    for (what, by) in [("12 hours went by", AT_MOST as i64), ("the clock was set back", -6 * 60 * 60)] {
        let desk = Desk::new(vec![apps::form(1)]);
        desk.fake.pass(Duration::from_secs(AT_MOST));
        assert_eq!(asked(&desk, program(1), Said::Job), 2);
        let before = desk.record().len();
        let (person, looks) = (says(Said::No), AtomicU64::new(0));
        let cancelled = || {
            if desk.record().len() == before + 1 && looks.fetch_add(1, Ordering::SeqCst) == 0 {
                desk.fake.world().date += by;
            }
            false
        };
        let call = Call { caller: program(1), person: &person, cancelled: &cancelled };
        desk.engine.act(&call, "Form", &import(2));
        if desk.record().len() != before + 1 {
            on.push(what);
        }
    }
    assert!(on.is_empty(), "went on though {on:?}");
}

/// "No" and "once" count for that call, and a yes for the connection it was given to.
#[test]
fn a_no_is_kept_by_nobody_and_a_yes_by_one() {
    let desk = Desk::new(vec![apps::form(1)]);
    assert_eq!(asked(&desk, program(1), Said::Once), 2);
    assert_eq!(asked(&desk, program(1), Said::Always), 2, "always isn't kept here");
    assert_eq!(asked(&desk, program(1), Said::No), 1);
    assert_eq!(asked(&desk, program(1), Said::Job), 2);
    assert_eq!(asked(&desk, program(1), Said::No), 0);
    // A name is no connection: the same name, another number, or no job at all.
    for other in [
        program(2),
        program(10),
        Caller { job: None, ..program(1) },
        Caller { job: Some("connection 1 ".into()), ..program(1) },
    ] {
        assert_eq!(asked(&desk, other, Said::No), 1);
    }
}
