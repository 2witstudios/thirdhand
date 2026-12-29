//! Lists of steps nobody wrote, on a desktop that misbehaves at random. Whatever happens, no receipt
//! may say more than is true, nothing risky may run without leave, nothing may hang, and the front goes
//! back at once.
//!
//!     cargo test -p engine --test generated                  2,000 lists
//!     LISTS=1000000 FIRST=7000000 cargo test --profile proof -p engine --test generated
//!     FIRST=123 LISTS=1 cargo test -p engine --test generated
//!
//! `THREADS=2` leaves the other cores to whoever is working on the computer.
//!
//! A list that shows a fault is cut down to the fewest steps and mishaps that still show it.
// The clock and the sleep are for the one that watches for a list that never ends.
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout, clippy::disallowed_methods)]

#[path = "generated/aim.rs"]
mod aim;
mod common;
#[path = "generated/fronts.rs"]
mod fronts;
#[path = "generated/leave.rs"]
mod leave;
#[path = "generated/marks.rs"]
mod marks;
#[path = "generated/pages.rs"]
mod pages;
#[path = "generated/scenario.rs"]
mod scenario;
#[path = "generated/tally.rs"]
mod tally;
#[path = "generated/truth.rs"]
mod truth;
#[path = "common/ways.rs"]
mod ways;

use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use scenario::Scenario;
use tally::Tally;
use truth::wrong;

fn setting(name: &str, or: u64) -> u64 {
    std::env::var(name).map_or(or, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// Leaves out one thing after another as long as something is still wrong.
fn shortest(mut worst: Scenario) -> Scenario {
    loop {
        let less = worst.shorter().into_iter().find(|s| wrong(s, &mut Tally::default()).is_some());
        match less {
            Some(s) => worst = s,
            None => return worst,
        }
    }
}

#[test]
fn no_list_of_steps_gets_a_false_word_out_of_it() {
    let (first, lists) = (setting("FIRST", 0), setting("LISTS", 2_000));
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = setting("THREADS", cores as u64) as usize;
    let next = AtomicU64::new(first);
    let bad: Mutex<Option<u64>> = Mutex::new(None);
    let all = Mutex::new(Tally::default());
    // What each thread is at, for the one that watches for a run without end.
    let at: Vec<(AtomicU64, Mutex<Instant>)> =
        (0..threads).map(|_| (AtomicU64::new(u64::MAX), Mutex::new(Instant::now()))).collect();
    let working = AtomicUsize::new(threads);
    let began = Instant::now();
    std::panic::set_hook(Box::new(|_| {}));
    std::thread::scope(|scope| {
        for (seed_at, since) in &at {
            let (next, bad, all, working) = (&next, &bad, &all, &working);
            scope.spawn(move || {
                let mut tally = Tally::default();
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= first + lists || bad.lock().unwrap().is_some() {
                        break;
                    }
                    *since.lock().unwrap() = Instant::now();
                    seed_at.store(seed, Ordering::Relaxed);
                    if wrong(&Scenario::from(seed), &mut tally).is_some() {
                        let mut bad = bad.lock().unwrap();
                        *bad = Some(bad.map_or(seed, |b| b.min(seed)));
                    }
                }
                seed_at.store(u64::MAX, Ordering::Relaxed);
                all.lock().unwrap().add(&tally);
                working.fetch_sub(1, Ordering::Relaxed);
            });
        }
        while working.load(Ordering::Relaxed) > 0 {
            std::thread::sleep(Duration::from_millis(20));
            for (seed, since) in &at {
                let seed = seed.load(Ordering::Relaxed);
                if seed != u64::MAX && since.lock().unwrap().elapsed() > Duration::from_secs(20) {
                    // Straight out: what a test prints is lost when it ends like this.
                    let _ = writeln!(std::io::stderr(), "HANG: seed {seed}\n{}", Scenario::from(seed));
                    std::process::exit(1);
                }
            }
        }
    });
    drop(std::panic::take_hook());
    let bad = *bad.lock().unwrap();
    if let Some(seed) = bad {
        let least = shortest(Scenario::from(seed));
        let (what, answer) = wrong(&least, &mut Tally::default()).unwrap();
        panic!("seed {seed}: {what}\n\nThe shortest list that shows it:\n{least}\nThe answer was:\n{answer}");
    }
    let tally = all.lock().unwrap();
    println!("{lists} lists from {first} in {:.1} s: {tally}", began.elapsed().as_secs_f64());
    // A run that never met the hard cases would prove nothing.
    if lists >= 2_000 {
        tally.enough(lists);
    }
}

/// Lists that a night found something wrong with: a list of options that was left open as it loaded, and an app that gave
/// no answer and the time a person thought, which were both held against the engine. And an app that was asked to come
/// forward, came late, and stayed. A key in an app of the person's own, which ended
/// later, and was then held against the engine. And a list that opened only
/// after it had been closed. And a text that is cut by no more than what isn't shown of it. And an app that
/// says only once the front is given back what its cursor is in.
#[test]
fn what_a_night_found_stays_mended() {
    for seed in [
        20_815_312_055,
        20_815_739_636,
        88_010_399,
        89_057_456,
        20_816_733_286,
        20_816_293_714,
        20_816_943_124,
        30_000_024_753,
    ] {
        let what = wrong(&Scenario::from(seed), &mut Tally::default());
        assert!(what.is_none(), "seed {seed}: {}", what.unwrap().0);
    }
}
