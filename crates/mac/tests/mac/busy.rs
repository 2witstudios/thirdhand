//! A page whose own script is busy just as it is seen again, as a big site's is: is a look then old, and is a button pressed that has
//! become another one since the agent last looked? On Windows it was 92 of 92 (run 52420024600), and never with a page that has nothing
//! to do. Covered and uncovered, the display off and on, minimised and back, and a page that stays covered while it is worked in.
//! The machine asks for a password only 300 s after the display went off (run 52421399302), and no round takes that long.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use mac_hands::clock;
use objc2_core_foundation::CFBoolean;
use serde_json::json;

use super::after::locked;
use super::old::{Rounds, cover, out_of_sight, outcome, parts, say, short, waits};
use super::{asleep, behind, pause, sh, state};

const ROUNDS: usize = 10;
/// The same with a page that has nothing to do, for comparison.
const IDLE: usize = 4;
/// How long after it is back it is looked at, at most.
const WATCHED: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Uncovered,
    Lit,
    Unminimised,
    /// It never comes back: thirdhand works in it from behind.
    StaysCovered,
}

fn epoch() -> i128 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as i128
}

fn until(most: u64, so: impl Fn() -> bool) -> bool {
    let end = clock::now() + Duration::from_millis(most);
    while !so() {
        if clock::now() >= end {
            return false;
        }
        pause(2);
    }
    true
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Case::Uncovered => "covered and uncovered",
            Case::Lit => "display off and on",
            Case::Unminimised => "minimised and back",
            Case::StaysCovered => "STAYS covered",
        }
    }

    fn hide(self, run: u32, folder: &Path) {
        match self {
            Case::Uncovered | Case::StaysCovered => cover(folder),
            Case::Lit => sh("pmset displaysleepnow"),
            Case::Unminimised => behind::minimise(run, CFBoolean::new(true)),
        }
        until(8000, || self.hidden(run));
        pause(2500);
    }

    fn hidden(self, run: u32) -> bool {
        if self == Case::Lit { asleep() } else { out_of_sight(run).is_ok() }
    }

    /// Brings it back as a person does, and returns as soon as that is so. Says why not, if it isn't.
    fn back(self, run: u32) -> Option<&'static str> {
        match self {
            Case::StaysCovered => return (!self.hidden(run)).then_some("it was in sight"),
            Case::Uncovered => drop(Command::new("pkill").args(["-x", "Cover"]).status()),
            Case::Unminimised => behind::minimise(run, CFBoolean::new(false)),
            Case::Lit => {
                let mut wakes = Command::new("caffeinate").args(["-u", "-t", "2"]).spawn().unwrap();
                std::thread::spawn(move || wakes.wait());
            }
        }
        let is = until(10_000, || !asleep() && !locked() && out_of_sight(run).is_err());
        (!is).then_some("it didn't come back without a lock")
    }
}

/// When the page said this, by its own clock, in ms from `zero`.
fn said_at(r: &Rounds<'_>, from: usize, start: &str, zero: i128) -> Option<i128> {
    let heard = r.heard.lock().unwrap();
    let line = heard.iter().skip(from).find(|l| l.starts_with(start))?;
    Some(line.rsplit(' ').next()?.parse::<i128>().ok()? - zero)
}

fn round(
    r: &mut Rounds<'_>,
    case: Case,
    (browser, run): (&str, u32),
    slow: u64,
    round: usize,
    folder: &Path,
) {
    let (who, name) = (short(browser), format!("{}, busy {slow} ms, {browser}", case.name()));
    let from = r.heard.lock().unwrap().len();
    say(who, &format!("slow {slow}"));
    let set = waits(r.heard, from, &format!("{who} Slow {slow}"), 3000).is_some();
    // What the agent saw last, with the page in sight.
    let was = r.n;
    let known = outcome(&parts(&r.look(browser), was)) == "true";
    case.hide(run, folder);
    let hidden = case.hidden(run);

    r.n += 1;
    let (n, from) = (r.n, r.heard.lock().unwrap().len());
    // Both pages, so that the other one is as new for its own round.
    for other in ["Chrome", "Safari"] {
        say(other, &format!("set {n}"));
    }
    let changed = waits(r.heard, from, &format!("{who} Set {n} "), 5000);
    pause(400);
    let hidden = hidden && case.hidden(run);
    let from = r.heard.lock().unwrap().len();
    if case == Case::StaysCovered && slow > 0 {
        // Nothing of ours makes it be seen, so it is told to be busy.
        say(who, &format!("busy {slow}"));
        waits(r.heard, from, &format!("{who} Busy "), 3000);
    }
    let left = case.back(run);
    let (zero, back) = (epoch(), clock::now());

    // Every other round the press comes first, with nothing looked at since the page changed.
    let looks_first = round.is_multiple_of(2);
    let (asked, mut looks) = (epoch() - zero, Vec::new());
    let mut look = |r: &mut Rounds<'_>| {
        let at = clock::now().since(back).as_millis();
        let seen = parts(&r.look(browser), n);
        looks.push((at, clock::now().since(back).as_millis(), outcome(&seen)));
        seen
    };
    let first = looks_first.then(|| look(r));
    let before = r.heard.lock().unwrap().len();
    let press = format!("{who} Pressed ");
    let pressed = || r.heard.lock().unwrap().iter().skip(before).any(|l| l.starts_with(&press));
    let order = if looks_first { "after a look" } else { "at once" };
    let step = json!({"do": "click", "target": format!("Press {was}")});
    let pressing = clock::now().since(back).as_millis();
    r.t.act(&format!("{name}: the old button, {order}"), browser, &step, &pressed);
    let answered = clock::now().since(back).as_millis();
    while clock::now().since(back) < WATCHED {
        if outcome(&look(r)) == "true" {
            break;
        }
        pause(50);
    }
    // A page that is busy hears of a press only afterwards.
    let wrong = waits(r.heard, before, &press, slow + 1500).is_some();

    // By when it was asked: a look that waits until the page is free, and then tells the truth, is a good one.
    waits(r.heard, from, &format!("{who} Free "), if slow > 0 { slow + 3000 } else { 0 });
    let begins = if case == Case::StaysCovered { "Busy" } else { "Seen visible" };
    let began = said_at(r, from, &format!("{who} {begins} "), zero);
    let free = said_at(r, from, &format!("{who} Free "), zero);
    let busy = slow == 0 || began.is_some() && free.is_some_and(|free| free > asked);

    let void = if !set || !known {
        Some("the agent didn't know the page to begin with")
    } else if !hidden {
        Some("it wasn't hidden all the while")
    } else if changed.is_none() {
        Some("the page hadn't changed")
    } else {
        left.or((case == Case::StaysCovered && !case.hidden(run)).then_some("it came in sight"))
    };
    let called = match void {
        Some(why) => format!("VOID, {why}: "),
        None if !busy => "WASN'T BUSY when it was asked: ".to_owned(),
        None => String::new(),
    };
    let counts = if called.is_empty() { "counts" } else { "doesn't count" };
    *r.counts.entry(format!("ROUNDS, {name}: {counts}")).or_default() += 1;
    let itself = changed.as_deref().and_then(|c| c.rsplit(' ').next()).unwrap_or("nothing");
    *r.counts
        .entry(format!("ITSELF, {called}{name}: when it changed the page called itself {itself}"))
        .or_default() += 1;
    if let Some(first) = &first {
        r.count(&format!("{called}{name}: first look"), first);
    }
    let press = if wrong { "WRONG PRESS" } else { "no wrong press" };
    *r.counts.entry(format!("{called}{name}, the old button {order}: {press}")).or_default() += 1;
    let old = looks.iter().rfind(|l| l.2 == "OLD").map(|l| l.0);
    let ever = if old.is_some() { "an OLD look within 8 s" } else { "no old look within 8 s" };
    *r.counts.entry(format!("{called}{name}: {ever}")).or_default() += 1;
    println!(
        "RESULT {name} {round}: void {void:?}, the page said {changed:?}; in ms after it was back: asked first {asked}, the page seen again or told to be busy {began:?}, free again {free:?}, press sent {pressing} and answered {answered}, {press}, last old look {old:?}, looks (asked, answered, what) {:?}; {}",
        looks.iter().take(6).collect::<Vec<_>>(),
        state()
    );
    if case == Case::StaysCovered {
        let _ = Command::new("pkill").args(["-x", "Cover"]).status();
    }
    // Until the page is itself again.
    pause(slow + 1000);
    if round == 0 {
        // A press of the button as it is now has to be heard, or "no wrong press" says nothing.
        let from = r.heard.lock().unwrap().len();
        let start = format!("{who} Pressed {n}");
        let heard = || r.heard.lock().unwrap().iter().skip(from).any(|l| l.starts_with(&start));
        let step = json!({"do": "click", "target": format!("Press {n}")});
        r.t.act(&format!("{name}: the button as it is now"), browser, &step, &heard);
        let is = waits(r.heard, from, &start, 1500).is_some();
        *r.counts.entry(format!("CONTROL, {name}: a right press is heard {is}")).or_default() += 1;
    }
}

pub(crate) fn all(r: &mut Rounds<'_>, runs: &[(&str, u32)], folder: &Path) {
    sh("sysadminctl -screenLock status");
    // The case that needs the display off is last, in case the machine locks for good.
    for case in [Case::StaysCovered, Case::Uncovered, Case::Unminimised, Case::Lit] {
        println!("\n==== {}", case.name());
        for (slow, rounds) in [(500, ROUNDS), (2000, ROUNDS), (0, IDLE)] {
            for n in 0..rounds {
                for browser in runs {
                    round(r, case, *browser, slow, n, folder);
                }
            }
        }
        r.t.table(case.name());
    }
}
