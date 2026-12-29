//! Pages that the browser had ready before they were seen: one that was left and comes back as it was kept, by the agent and by the person,
//! and one that Chrome made ready ahead of a link. Each becomes another just as it is seen, and its script is busy then.

use std::process::Command;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use mac_hands::clock;
use serde_json::{Value, json};

use super::shop::{SAID, SLOW, mark, number, pause, said};
use super::{Trial, hardware, raw};

/// What the browser calls its button for Back or Forward.
fn bar(browser: &str, forward: bool) -> &'static str {
    match (browser, forward) {
        ("Safari", false) => "Go back",
        ("Safari", true) => "Go forward",
        (_, false) => "Back",
        (_, true) => "Forward",
    }
}

/// The person has this browser in front, and presses a key as from the hardware, or its button.
fn person(browser: &str, run: i32, forward: bool, by_key: bool) {
    if by_key {
        hardware::key(if forward { 30 } else { 33 }, true);
    } else {
        hardware::press(&raw::find(run, "AXButton", bar(browser, forward)).expect("no such button"));
    }
}

/// What it became as it came back as the browser had kept it.
fn came_back(from: usize) -> String {
    let changed = said(from, "changed ", 10_000);
    changed
        .unwrap_or_else(|| panic!("it didn't come back as it was kept: {:?}", &SAID.lock().unwrap()[from..]))
}

impl Trial {
    fn opens(&self, address: &str) {
        let mut open = Command::new("open");
        open.args(["-a", self.browser]);
        if self.browser != "Safari" {
            open.args([
                "-n",
                "--args",
                &format!("--user-data-dir={}", self.folder.join("profile").display()),
            ]);
        }
        assert!(open.arg(address).status().unwrap().success());
    }

    /// Whether a look or a press goes by the page as it was. `told`: what the agent heard of the window as its own step brought the page back.
    /// Of two rounds one asks for the button as it was. A person who has just used the computer can hold a press up, so then only a wrong one
    /// counts (`theirs`).
    fn goes_by(&self, what: &str, n: usize, was: u64, from: usize, told: &str, theirs: bool) {
        let changed = came_back(from);
        let began = clock::now();
        let look = self.look().text;
        let (looked, free) = (clock::now().since(began), said(from, "free", 0).is_some());
        let old = [told, &look].map(|text| text.contains(&format!("\"Buy {was}\"")));
        let want = if n.is_multiple_of(2) { was } else { number(&changed) };
        let pressed = mark();
        let out = self.act(&json!([{"do": "click", "target": format!("Buy {want}")}]));
        let heard = said(pressed, "pressed ", 500);
        let right = (number(&changed) == want).then(|| format!("pressed {want} {want}"));
        let wrong = heard.is_some() && heard != right;
        println!(
            "       {what}, {n}, is {changed}, was {was}: told as it was by the step and by the look {old:?}, which took {looked:?} (free by then {free}), wanted {want}, heard {heard:?}"
        );
        let all = old.map(usize::from).iter().sum::<usize>() + usize::from(wrong);
        self.wrong.set(self.wrong.get() + all);
        let good = all == 0 && (theirs || heard == right);
        assert!(self.planted || self.counts.get() || good, "{heard:?}: {look}\n{}", out.text);
        assert!(said(from, "free", 5000).is_some(), "it wasn't busy");
    }

    /// The agent's step, and what it says of the window after it.
    fn does(&self, steps: &Value) -> String {
        let out = self.act(steps);
        assert!(!out.failed, "{}", out.text);
        out.text
    }

    /// By Accessibility, past the hands. macOS doesn't count that as a touch of the person's.
    fn presses(&self, button: &str) {
        raw::press(&raw::find(self.pid, "AXButton", button).unwrap_or_else(|| panic!("no {button}")));
    }

    fn bar(&self, forward: bool) -> &'static str {
        bar(self.browser, forward)
    }

    fn comes_to_the_front(&self) {
        assert!(Command::new("open").args(["-a", self.browser]).status().unwrap().success());
        pause(1000);
    }

    /// Back and Forward to a page that the agent has read before, by the agent and by the person.
    pub(super) fn back(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/away"));
        self.until("\"On\"");
        self.does(&json!([{"do": "click", "target": "On"}]));
        self.until("\"Buy 500\"");
        self.comes_to_the_front();
        let mut was = 500;
        let area = || raw::find(self.pid, "AXWebArea", "").expect("no page");
        let agents = |steps: Value| move || self.does(&steps);
        let theirs = |forward, by_key| {
            move || {
                person(self.browser, self.pid, forward, by_key);
                String::new()
            }
        };
        let ways: [(&str, bool, &dyn Fn() -> String); 8] = [
            (
                "Back, the agent by the page's button",
                false,
                &agents(json!([{"do": "click", "target": "Return"}])),
            ),
            (
                "Back, the agent by the browser's button",
                false,
                &agents(json!([{"do": "click", "target": self.bar(false)}])),
            ),
            (
                "Back, the agent by the key",
                false,
                &agents(json!([{"do": "front"}, {"do": "press", "target": "cmd+["}])),
            ),
            ("Back, past the hands", false, &|| {
                self.presses("Return");
                String::new()
            }),
            ("Back, the person by the button", false, &theirs(false, false)),
            ("Back, the person by the key", false, &theirs(false, true)),
            (
                "Forward, the agent by the browser's button",
                true,
                &agents(json!([{"do": "click", "target": self.bar(true)}])),
            ),
            ("Forward, the person by the key", true, &theirs(true, true)),
        ];
        for (what, forward, comes) in ways {
            for n in 0..self.rounds / 5 * self.times {
                self.look();
                let (left, before) = (mark(), area());
                self.presses(if forward { self.bar(false) } else { "Leave it" });
                said(left, "away", 10_000).expect("it wasn't left");
                pause(600);
                let (from, away) = (mark(), area());
                let told = comes();
                came_back(from);
                self.goes_by(what, n, was, from, &told, what.contains("person"));
                // Safari names its page only once the script is done.
                println!(
                    "       ELEMENTS: the page after the link is the one before it {}, and the one after Back is {}",
                    away == before,
                    area() == before
                );
                was += 1;
                pause(300);
            }
            println!("       {what}: {} wrong so far", self.wrong.get());
        }
        self.row("Back and Forward");
    }

    /// The person goes Back to a page that no agent has read, right after a click of the agent's that leads nowhere, or just before one.
    pub(super) fn unread(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/away"));
        self.until("\"Unread\"");
        self.comes_to_the_front();
        for n in 0..self.times {
            for (after, by_key) in [50, 200, 500]
                .into_iter()
                .flat_map(|ms| [(Some(ms), false), (Some(ms), true)])
                .chain([(None, true)])
            {
                let from = mark();
                self.presses("Unread");
                said(from, "fresh", 10_000).expect("the unread page didn't come");
                pause(500);
                let from = mark();
                self.presses("Leave it");
                said(from, "away", 10_000).expect("it wasn't left");
                self.until("\"Nothing\"");
                // No touch before the step counts any more.
                pause(2500);
                let (from, browser, run) = (mark(), self.browser, self.pid);
                let told = std::thread::scope(|all| {
                    all.spawn(move || {
                        if let Some(ms) = after {
                            said(from, "nothing", 5000).expect("the click didn't come");
                            pause(ms);
                        }
                        person(browser, run, false, by_key);
                    });
                    if after.is_none() {
                        pause(100);
                    }
                    self.act(&json!([{"do": "click", "target": "Nothing"}])).text
                });
                let what = format!(
                    "Back to an unread page, {after:?} ms after the agent's click, by a key {by_key}"
                );
                self.goes_by(&what, n, 500, from, &told, true);
                let from = mark();
                self.presses("Leave it");
                said(from, "away", 10_000).expect("it wasn't left");
                pause(500);
            }
        }
        self.row("Back to an unread page");
    }

    /// A link that the agent follows isn't waited for.
    pub(super) fn links(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/plain?0"));
        self.until("Page 0");
        pause(3500);
        let (mut longest, mut waited) = (Duration::ZERO, 0);
        for n in 1..=10 {
            let began = clock::now();
            self.does(&json!([{"do": "click", "target": "Next"}]));
            let (step, later) = (clock::now().since(began), if n % 2 == 0 { 10 } else { 0 });
            pause(later * 1000);
            let began = clock::now();
            self.until(&format!("Page {n}"));
            let look = clock::now().since(began);
            println!("       a link, {n}: the step took {step:?}, and the look {later} s later {look:?}");
            longest = longest.max(look).max(step);
            waited += usize::from(step.max(look) > Duration::from_millis(2900));
        }
        println!(
            "RESULT {}: {waited} of 10 plain links were waited for, the longest {longest:?}",
            self.browser
        );
        assert!(self.counts.get() || waited == 0, "a link was waited for");
    }

    /// A link that leads to another website is told within 5 s of the click, however it is waited for.
    pub(super) fn across(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/across?0"));
        self.until("Site 0 on 127.0.0.1");
        pause(3500);
        let mut took = Vec::new();
        for n in 1..=10 {
            let site = if n % 2 == 0 { "127.0.0.1" } else { "localhost" };
            let began = clock::now();
            self.does(&json!([{"do": "click", "target": "Next"}]));
            self.until(&format!("Site {n} on {site}"));
            took.push(clock::now().since(began));
            println!("       a link to another website, {n}: told after {:?}", took[n - 1]);
        }
        let over = |ms| took.iter().filter(|t| **t > Duration::from_millis(ms)).count();
        println!("RESULT {}: {} of 10 links to another website were waited for", self.browser, over(2900));
        assert!(self.counts.get() || over(5000) == 0, "a page of another website wasn't told in time");
    }

    /// Chrome alone does this. A known limit where the agent's own click leads there, so it is only counted, in a trial.
    pub(super) fn ahead(&self, port: u16) {
        let counts = self.counts.replace(true);
        for n in 0..self.rounds / 2 {
            let from = mark();
            let slow = if n % 4 < 2 { 500 } else { 2000 };
            self.opens(&format!("http://127.0.0.1:{port}/before?{slow}"));
            said(from, "readied", 10_000).expect("Chrome didn't make it ready");
            self.until("\"Go on\"");
            let from = mark();
            let told = self.does(&json!([{"do": "click", "target": "Go on"}]));
            self.goes_by("made ready ahead", n, 700, from, &told, false);
        }
        println!("RESULT made ready ahead: {} wrong", self.wrong.take());
        self.counts.set(counts);
    }

    /// The look alone, right after the person has brought the window back.
    pub(super) fn looks(&self) {
        for (what, minimised) in [("covered, then a look", false), ("minimised, then a look", true)] {
            for n in 0..self.rounds / 2 {
                SLOW.store(if n % 4 < 2 { 500 } else { 2000 }, SeqCst);
                let (from, was) = (mark(), self.now());
                if minimised {
                    raw::minimises(self.pid, true)
                } else {
                    self.covers()
                }
                said(from, "changed ", 10_000).expect("the page wasn't hidden");
                pause(300);
                if minimised {
                    raw::minimises(self.pid, false)
                } else {
                    self.uncovers()
                }
                said(from, "seen", 10_000).expect("it wasn't seen again");
                self.goes_by(what, n, was, from, "", false);
                pause(300);
            }
            self.row(what);
        }
    }

    /// The hands are built so that they hear of no tab. The person goes to another one, or there and back, and the 3 seconds begin anew.
    pub(super) fn unnamed(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/often"));
        self.until("\"Buy 900\"");
        self.comes_to_the_front();
        let to = |title| raw::press(&raw::find(self.pid, "AXRadioButton", title).expect("no such tab"));
        let (mut late, mut quick, mut was) = (0, 0, ("Often", "\"Buy 900\""));
        for n in 0..12 {
            let other = if was.0 == "Often" { ("Shop", "\"Buy 1") } else { ("Often", "\"Buy 900\"") };
            // It has been in sight for long enough, and is told at once unless its script is busy.
            self.until(was.1);
            pause(3500);
            let before = clock::now();
            self.until(was.1);
            let before = clock::now().since(before);
            to(other.0);
            let back = n % 3 == 0;
            if back {
                pause(2000);
                to(was.0);
                pause(100);
            } else {
                (was, _) = (other, pause(700));
            }
            let began = clock::now();
            self.until(was.1);
            let took = clock::now().since(began);
            println!(
                "       no tab named, {n}, to {}, there and back {back}: told after {took:?}, before it after {before:?}",
                was.0
            );
            // A script that is busy makes a look slow too, so without a change it has to be quicker than this.
            let slow = |t| t >= Duration::from_secs(2);
            quick += usize::from(!slow(before));
            late += usize::from(slow(took));
        }
        println!("RESULT {}: {late} of 12 changes of tab were noticed though no tab is named", self.browser);
        assert_eq!(quick, 12, "a look was slow without a change, so its round shows nothing");
        assert_eq!(late, 12, "a change of tab wasn't noticed");
    }

    /// In sight all the while, and its script is busy for 1.5 s of every 4. Whether it is told, and how long a look takes.
    pub(super) fn often(&self, port: u16) {
        self.opens(&format!("http://127.0.0.1:{port}/often"));
        let (began, mut told) = (clock::now(), 0);
        for n in 0..30 {
            let from = clock::now();
            let is = self.look().text.contains("\"Buy 900\"");
            println!(
                "       often busy, {n}: told {is}, {:?} from the start, the look took {:?}",
                from.since(began),
                clock::now().since(from)
            );
            told += usize::from(is);
            pause(700);
        }
        println!("RESULT {}, often busy: told in {told} of 30 looks", self.browser);
    }

    /// The person types in another app all the while. How often a link waits then is the price, so it is only counted.
    pub(super) fn typing(&self, port: u16) {
        let notes = self.folder.join("notes.txt");
        std::fs::write(&notes, "").unwrap();
        assert!(Command::new("open").args(["-a", "TextEdit"]).arg(&notes).status().unwrap().success());
        pause(3000);
        let (counts, over) = (self.counts.replace(true), std::sync::atomic::AtomicBool::new(false));
        println!("RESULT {}, the person types in TextEdit from here:", self.browser);
        std::thread::scope(|all| {
            all.spawn(|| {
                // The page is opened first, and that brings the browser forward.
                pause(2000);
                let _ = Command::new("open").args(["-a", "TextEdit"]).status();
                pause(1000);
                while !over.load(SeqCst) {
                    hardware::key(7, false);
                    pause(400);
                }
            });
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.links(port)));
            over.store(true, SeqCst);
        });
        self.counts.set(counts);
        let _ = Command::new("pkill").args(["-KILL", "-x", "TextEdit"]).status();
        pause(2500);
    }
}
