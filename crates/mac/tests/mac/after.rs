//! Is the first look right after a lock, a screen saver or a dark display old? The page changes while that lasts. And does macOS tell
//! a program of each of them, also of a short one? `listens.swift` writes down what it is told.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use mac_hands::clock;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, CGSessionCopyCurrentDictionary,
};
use serde_json::json;

use super::old::{BROWSERS, Rounds, out_of_sight, parts, say, short, waits};
use super::{asleep, form, pause, sh, state};

const ROUNDS: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    /// As the machine is set up: with the display off macOS says that the screen is locked, and waking ends that.
    Lock,
    Saver,
    Dark,
}

fn now() -> u128 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis()
}

fn locked() -> bool {
    CGSessionCopyCurrentDictionary().is_some_and(|said| {
        // SAFETY: it is a dictionary with names for keys, as its documentation says.
        let said: CFRetained<CFDictionary<CFString, CFType>> = unsafe { CFRetained::cast_unchecked(said) };
        said.get(&CFString::from_static_str("CGSSessionScreenIsLocked")).is_some()
    })
}

fn saver() -> bool {
    Command::new("pgrep").args(["-x", "ScreenSaverEngine"]).output().unwrap().status.success()
}

fn moves(by: f64) {
    let to = CGPoint { x: 300.0 + by, y: 300.0 };
    let event = CGEvent::new_mouse_event(None, CGEventType::MouseMoved, to, CGMouseButton::Left);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Lock => "the display wakes, no password",
            Kind::Saver => "a screen saver ends, nothing set to lock",
            Kind::Dark => "the display wakes, nothing set to lock",
        }
    }

    fn begin(self) {
        let how = match self {
            Kind::Saver => "open -a ScreenSaverEngine",
            Kind::Lock | Kind::Dark => "pmset displaysleepnow",
        };
        assert!(Command::new("sh").args(["-c", how]).status().unwrap().success());
    }

    fn lasts(self) -> bool {
        match self {
            Kind::Lock => locked(),
            Kind::Saver => saver(),
            Kind::Dark => asleep(),
        }
    }

    /// Ends it as a person's hand on the mouse does. Gives when it was over, or nothing if it isn't within 10 s.
    fn end(self) -> Option<engine::hands::Moment> {
        let from = clock::now();
        let mut wakes = Command::new("caffeinate").args(["-u", "-t", "1"]).spawn().unwrap();
        let mut n = 0.0;
        let mut over = None;
        while clock::now().since(from) < Duration::from_secs(10) {
            if self == Kind::Saver {
                n += 7.0;
                moves(n % 140.0);
            }
            if !self.lasts() {
                over = Some(clock::now());
                break;
            }
            pause(2);
        }
        std::thread::spawn(move || wakes.wait());
        over
    }
}

struct Told(PathBuf);

impl Told {
    fn all(&self) -> Vec<(u128, String)> {
        let text = std::fs::read_to_string(&self.0).unwrap_or_default();
        text.lines()
            .filter_map(|l| l.split_once(' ').map(|(at, what)| (at.parse().unwrap_or(0), what.to_owned())))
            .collect()
    }

    /// What macOS told since then, each with the ms after it.
    fn since(&self, from: u128) -> Vec<String> {
        let new = self.all().into_iter().filter(|(at, _)| *at >= from);
        new.map(|(at, what)| format!("{} ms {}", at - from, what.rsplit('.').next().unwrap())).collect()
    }
}

/// One time: it begins, the page changes, it ends, and both browsers are looked at, at once.
fn once(r: &mut Rounds<'_>, told: &Told, runs: &[(&str, u32)], name: &str, kind: Kind, round: usize) {
    for (browser, _) in runs {
        r.look(browser);
    }
    let began = now();
    kind.begin();
    let from = clock::now();
    while !kind.lasts() && clock::now().since(from) < Duration::from_secs(8) {
        pause(20);
    }
    pause(2500);
    let (on, during) = (kind.lasts(), state());
    r.n += 1;
    let (n, heard) = (r.n, r.heard.lock().unwrap().len());
    for (browser, _) in runs {
        say(short(browser), &format!("set {n}"));
    }
    let said = |browser: &str, most| waits(r.heard, heard, &format!("{} Set {n} ", short(browser)), most);
    let meanwhile = runs.iter().map(|(b, _)| said(b, 2000)).collect::<Vec<_>>();
    println!("RESULT {name} {round}: lasts {on}, saver {}, {during}; the pages say {meanwhile:?}", saver());
    for (browser, _) in runs {
        let text = r.t.engine.look(&super::call(), Some(browser), None, None).text;
        let seen = parts(&text, n);
        r.count(&format!("WHILE IT LASTS: {name}, {browser}"), &seen);
        println!(
            "RESULT {name} {round}, {browser}, a look meanwhile: {seen:?}, {}",
            text.lines().next().unwrap_or_default().chars().take(140).collect::<String>()
        );
    }
    // Once a kind it lasts longer, as macOS may put away what nobody looked at for a while.
    pause(if round == ROUNDS - 1 { 60_000 } else { 1500 });
    let still = kind.lasts();
    let ended = now();
    let Some(over) = kind.end() else { return println!("RESULT {name} {round}: VOID, it didn't end") };
    let after = |m: engine::hands::Moment| m.since(over).as_millis();

    let mut order: Vec<_> = runs.to_vec();
    if !round.is_multiple_of(2) {
        order.reverse();
    }
    let mut open = Vec::new();
    for (browser, run) in &order {
        // Whether the page had changed by itself before we looked, by its own word.
        let changed = said(browser, 0).is_some();
        let at = clock::now();
        let text = r.t.engine.look(&super::call(), Some(browser), None, None).text;
        let first = parts(&text, n);
        r.count(&format!("{name}, {browser}"), &first);
        let right = first.iter().all(|(_, how)| *how == "true");
        println!(
            "RESULT {name} {round}, {browser}, FIRST LOOK: true {right}, {first:?}, lasted to the end {still}, asked {} ms after the end, answered {} ms after it, the page had changed {changed}, window {:?}",
            after(at),
            after(clock::now()),
            out_of_sight(*run)
        );
        if !right {
            println!("       {}", text.replace('\n', " / ").chars().take(600).collect::<String>());
            open.push(*browser);
        }
    }
    let end = over + Duration::from_secs(10);
    while !open.is_empty() && clock::now() < end {
        open.retain(|browser| {
            let text = r.t.engine.look(&super::call(), Some(browser), None, None).text;
            let right = parts(&text, n).iter().all(|(_, how)| *how == "true");
            if right {
                println!("RESULT {name} {round}, {browser}: true {} ms after the end", after(clock::now()));
            }
            !right
        });
        pause(20);
    }
    for browser in open {
        println!("RESULT {name} {round}, {browser}: STILL not true 10 s after the end");
    }
    for (browser, _) in &order {
        let from = r.heard.lock().unwrap().len();
        let start = format!("{} Pressed {n}", short(browser));
        let done = || r.heard.lock().unwrap().iter().skip(from).any(|l| l.starts_with(&start));
        let step = json!({"do": "click", "target": format!("Press {n}")});
        r.t.act(&format!("{name}, {browser}: press afterwards"), browser, &step, &done);
        let text = r.t.engine.look(&super::call(), Some(browser), None, None).text;
        let seen = parts(&text, n);
        r.count(&format!("after a step: {name}, {browser}"), &seen);
        println!("RESULT {name} {round}, {browser}, a look after the step: {seen:?}");
    }
    println!(
        "RESULT {name} {round}: macOS told {:?}; it was ended at {} ms",
        told.since(began),
        ended - began
    );
    println!("       {}", state());
}

/// Does macOS tell of one that is over at once?
fn short_ones(told: &Told, kind: Kind) {
    for ms in [0, 0, 0, 100, 300, 1000] {
        let began = now();
        kind.begin();
        pause(ms);
        let seen = kind.lasts();
        let over = kind.end().is_some();
        let took = now() - began;
        pause(3000);
        println!(
            "RESULT a short {kind:?}, ended after {ms} ms: seen by asking {seen}, over {over} after {took} ms, macOS told {:?}; {}",
            told.since(began),
            state()
        );
    }
}

pub(crate) fn all(r: &mut Rounds<'_>, runs: &[(&str, u32); BROWSERS.len()], folder: &Path) {
    let program = folder.join("listens");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/listens.swift");
    let made = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&program).status();
    assert!(made.unwrap().success());
    let told = Told(folder.join("told.txt"));
    let mut listens = Command::new(&program).arg(&told.0).spawn().unwrap();
    form::wait("the listener", || (!told.all().is_empty()).then_some(()));
    pause(1000);
    sh("sysadminctl -screenLock status");
    for kind in [Kind::Lock, Kind::Saver, Kind::Dark] {
        if kind == Kind::Saver {
            // From here on nothing is to lock. macOS changes this only for whoever knows the account's password.
            sh("sysadminctl -screenLock off -password \"$WORD\"; sysadminctl -screenLock status");
        }
        for covered in [false, true] {
            let name = format!("{}, {}", kind.name(), if covered { "covered" } else { "in sight" });
            println!("\n==== {name}");
            if covered {
                super::old::cover(folder);
                pause(3000);
            }
            for round in 0..ROUNDS {
                once(r, &told, runs, &name, kind, round);
            }
            super::old::uncover();
            r.t.table(&name);
        }
        short_ones(&told, kind);
    }
    let _ = listens.kill();
    let _ = listens.wait();
}
