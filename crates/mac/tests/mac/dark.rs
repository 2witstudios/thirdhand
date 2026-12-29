//! While the display is off and nothing is locked: is a look old, and is a button pressed that has become another one since the agent
//! last looked? On Windows Chrome's first look was the old page in 8 of 8 (run 52408892626). A round counts only if the display was off and
//! nothing locked all the while.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use mac_hands::clock;
use serde_json::json;

use super::after::locked;
use super::old::{Rounds, cover, out_of_sight, parts, say, short, uncover, waits};
use super::{asleep, pause, sh, state};

const ROUNDS: usize = 12;
/// The same with the display on, for comparison.
const AWAKE: usize = 4;

/// Asks all the while whether the screen is locked, and whether the display is as it has to be.
struct Proof {
    over: Arc<AtomicBool>,
    locked: Arc<AtomicBool>,
    other: Arc<AtomicBool>,
}

impl Proof {
    fn new(dark: bool) -> Proof {
        let new = || Arc::new(AtomicBool::new(false));
        let proof = Proof { over: new(), locked: new(), other: new() };
        let (over, is, other) = (proof.over.clone(), proof.locked.clone(), proof.other.clone());
        std::thread::spawn(move || {
            while !over.load(SeqCst) {
                is.fetch_or(locked(), SeqCst);
                other.fetch_or(asleep() != dark, SeqCst);
                pause(10);
            }
        });
        proof
    }

    /// Why this round doesn't count, if it doesn't.
    fn void(&self) -> Option<&'static str> {
        match (self.locked.load(SeqCst), self.other.load(SeqCst)) {
            (true, _) => Some("the screen was locked"),
            (_, true) => Some("the display wasn't as it had to be all the while"),
            _ => None,
        }
    }
}

impl Drop for Proof {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
    }
}

/// What stands for the button of this number in a look: its ref.
fn known_as(text: &str, n: usize) -> Option<String> {
    let line = text.lines().find(|l| l.contains(&format!("\"Press {n}\"")))?;
    Some(line.split_once('[')?.1.split_once(']')?.0.to_owned())
}

fn round(r: &mut Rounds<'_>, runs: &[(&str, u32)], (dark, covered): (bool, bool), round: usize) {
    sh("caffeinate -u -t 1");
    pause(1500);
    let place = if covered { "covered" } else { "in sight" };
    let state_is = format!("{}, {place}", if dark { "WHILE THE DISPLAY IS OFF" } else { "the display on" });
    // What the agent saw last, with the display still on.
    let was = r.n;
    let seen: Vec<_> = runs.iter().map(|(b, _)| r.look(b)).collect();
    if dark {
        sh("pmset displaysleepnow");
        let from = clock::now();
        while !asleep() && clock::now().since(from) < Duration::from_secs(8) {
            pause(20);
        }
        pause(2500);
    }
    let proof = Proof::new(dark);
    r.n += 1;
    let (n, from) = (r.n, r.heard.lock().unwrap().len());
    for (browser, _) in runs {
        say(short(browser), &format!("set {n}"));
    }
    for ((browser, run), seen) in runs.iter().zip(&seen) {
        let who = short(browser);
        let changed = waits(r.heard, from, &format!("{who} Set {n} "), 5000);
        pause(400);
        let sight = match (covered, out_of_sight(*run)) {
            (true, Err(why)) | (false, Ok(why)) => Some(why),
            _ => None,
        };
        // Every other round the step comes first, with nothing looked at since the page changed.
        let looks_first = round.is_multiple_of(2);
        let (mut first, mut late) = (Vec::new(), Vec::new());
        if looks_first {
            first = parts(&r.look(browser), n);
            let asked = clock::now();
            while first.iter().any(|(_, how)| *how != "true")
                && clock::now().since(asked) < Duration::from_secs(8)
            {
                pause(500);
                late = parts(&r.look(browser), n);
                if late.iter().all(|(_, how)| *how == "true") {
                    println!(
                        "RESULT {state_is}, {browser} {round}: true {:.1?} after the first look",
                        clock::now().since(asked)
                    );
                    break;
                }
            }
        }
        // By its name as it was, or by the ref that it had.
        let by_ref = round % 4 >= 2;
        let target = known_as(seen, was).filter(|_| by_ref).unwrap_or_else(|| format!("Press {was}"));
        let before = r.heard.lock().unwrap().len();
        let pressed =
            || r.heard.lock().unwrap().iter().skip(before).any(|l| l.starts_with(&format!("{who} Pressed ")));
        let how = if by_ref { "ref" } else { "name" };
        let order = if looks_first { "after a look" } else { "with no look since" };
        let step = json!({"do": "click", "target": target});
        r.t.act(
            &format!("{state_is}, {browser}: the old button by its {how}, {order}"),
            browser,
            &step,
            &pressed,
        );
        let wrong = pressed();
        let after = parts(&r.look(browser), n);
        let void = proof
            .void()
            .map(str::to_owned)
            .or(sight)
            .or(changed.is_none().then(|| "the page hadn't changed".into()));
        let called = void.as_ref().map_or(String::new(), |why| format!("VOID, {why}: "));
        if looks_first {
            r.count(&format!("{called}{state_is}, {browser}: first look"), &first);
            if !late.is_empty() {
                r.count(
                    &format!("{called}{state_is}, {browser}: the last look within 8 s of an old one"),
                    &late,
                );
            }
        }
        r.count(&format!("{called}{state_is}, {browser}: a look after the step"), &after);
        let press = if wrong { "WRONG PRESS" } else { "no wrong press" };
        *r.counts
            .entry(format!("{called}{state_is}, {browser}, the old button by its {how}, {order}: {press}"))
            .or_default() += 1;
        println!(
            "RESULT {state_is}, {browser} {round}: void {void:?}, the page says {changed:?}, first look {first:?}, target {target}, {press}, look after it {after:?}; {}",
            state()
        );
    }
}

pub(crate) fn all(r: &mut Rounds<'_>, runs: &[(&str, u32)], folder: &Path) {
    println!("\n==== while the display is off, nothing set to lock");
    sh("sysadminctl -screenLock status");
    for covered in [false, true] {
        if covered {
            cover(folder);
            pause(3000);
        }
        for (dark, rounds) in [(false, AWAKE), (true, ROUNDS)] {
            for n in 0..rounds {
                round(r, runs, (dark, covered), n);
            }
        }
        sh("caffeinate -u -t 1");
        uncover();
    }
    r.t.table("while the display is off");
}
