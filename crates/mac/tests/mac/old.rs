//! Can what is read of a web page be old? With no lock: a page that changes by itself while its window is covered, minimised, on another
//! desktop, or while the display is off. The page tells a server of ours of each change, whether it is hidden, and whether it draws.

use std::collections::BTreeMap;
use std::io::Write;
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use mac_hands::clock;
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGMainDisplayID, CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo,
    CGWindowListOption, kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
};
use serde_json::{Value, json};

use super::form::{self, Form};
use super::{Heard, Trial, behind, call, pause, pid, sh, state};

pub(crate) const BROWSERS: [&str; 2] = ["Google Chrome", "Safari"];
const ROUNDS: usize = 10;

pub(crate) const PAGE: &str = r#"<!doctype html><title>Page</title><p id=now>Now 0</p><button id=b>Press 0</button>
<label><input type=checkbox id=c> News</label> <label>Field <input id=f></label>
<script>
const q = new URLSearchParams(location.search), who = q.get("who");
const heard = what => fetch("/heard/" + encodeURIComponent(who + " " + what), {keepalive: true});
let n = q.get("n") || "0";
let slow = 0;
document.onvisibilitychange = () => {
  heard("Seen " + document.visibilityState + " " + Date.now());
  if (slow && document.visibilityState == "visible") works(slow);
};
const works = ms => { const end = performance.now() + ms; while (performance.now() < end); heard("Free " + Date.now()); };
const show = how => {
  document.title = "Page " + n; now.textContent = "Now " + n; b.textContent = "Press " + n; f.value = "value " + n;
  heard(how + " " + n + " " + document.visibilityState);
  const mine = n; requestAnimationFrame(() => heard("Drew " + mine));
};
show("Loaded");
b.onclick = () => heard("Pressed " + n);
c.onchange = () => heard("News " + c.checked);
f.oninput = () => heard("Field " + f.value);
new EventSource("/events?" + who).onmessage = e => {
  const [what, to] = e.data.split(" ");
  if (what == "set") { n = to; show("Set"); }
  if (what == "slow") { slow = +to; heard("Slow " + to); }
  if (what == "busy") heard("Busy " + Date.now()).then(() => works(+to));
  if (what == "go") {
    const host = location.hostname == "localhost" ? "127.0.0.1" : "localhost";
    location.href = `http://${host}:${location.port}/old?who=${who}&n=${to}`;
  }
};
</script>"#;

/// The pages that listen, each by its browser's name.
static LISTENING: Mutex<Vec<(String, TcpStream)>> = Mutex::new(Vec::new());

/// The page waits for what is said to it.
pub(crate) fn listens(who: &str, mut to: TcpStream) {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\r\n";
    let _ = to.write_all(head.as_bytes());
    LISTENING.lock().unwrap().push((who.to_owned(), to));
}

pub(crate) fn say(who: &str, what: &str) {
    let line = format!("data: {what}\n\n");
    LISTENING.lock().unwrap().retain_mut(|(w, to)| w != who || to.write_all(line.as_bytes()).is_ok());
}

/// Without a space, as it stands in the address.
pub(crate) fn short(browser: &str) -> &str {
    browser.rsplit(' ').next().unwrap()
}

/// The ordinary windows on the screen, the front one first: whose, and where.
fn windows() -> Vec<(u32, CGRect)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<objc2_core_foundation::CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (owner, layer, bounds) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowBounds) };
    let mut windows = Vec::new();
    for w in all.iter() {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64));
        let at = w.get(bounds);
        let mut rect = CGRect::default();
        // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
        let known = unsafe {
            CGRectMakeWithDictionaryRepresentation(at.as_ref().and_then(|b| b.downcast_ref()), &raw mut rect)
        };
        if let (Some(owner), Some(0), true) = (number(owner), number(layer), known) {
            windows.push((owner as u32, rect));
        }
    }
    windows
}

fn on_screen(r: CGRect) -> CGRect {
    let screen = CGDisplayBounds(CGMainDisplayID());
    let ends = |at: f64, long: f64, from: f64, most: f64| (at.max(from), (at + long).min(from + most));
    let (left, right) = ends(r.origin.x, r.size.width, screen.origin.x, screen.size.width);
    let (top, bottom) = ends(r.origin.y, r.size.height, screen.origin.y, screen.size.height);
    CGRect::new(CGPoint::new(left, top), CGSize::new((right - left).max(0.0), (bottom - top).max(0.0)))
}

/// Whether nothing of this app's windows can be seen, and why.
pub(crate) fn out_of_sight(pid: u32) -> Result<String, String> {
    let all = windows();
    let Some(at) = all.iter().position(|w| w.0 == pid && w.1.size.height > 100.0) else {
        return Ok("not on the screen".into());
    };
    // Only what is on the screen can be seen or covered.
    let its = on_screen(all[at].1);
    let over = |r: &CGRect| {
        r.origin.x <= its.origin.x
            && r.origin.y <= its.origin.y
            && r.origin.x + r.size.width >= its.origin.x + its.size.width
            && r.origin.y + r.size.height >= its.origin.y + its.size.height
    };
    match all[..at].iter().find(|w| w.0 != pid && over(&w.1)) {
        Some(_) => Ok("another app's window lies over all of it".into()),
        None => Err(format!("it can be seen: {its:?}")),
    }
}

/// Waits for the page's own word, and gives all of it since `from`.
pub(crate) fn waits(heard: &Heard, from: usize, start: &str, most: u64) -> Option<String> {
    let end = clock::now() + Duration::from_millis(most);
    loop {
        if let Some(line) = heard.lock().unwrap().iter().skip(from).find(|l| l.starts_with(start)) {
            return Some(line.clone());
        }
        if clock::now() >= end {
            return None;
        }
        pause(5);
    }
}

/// What a look says of this state of the page: each part as it is now, as it was, or neither.
pub(crate) fn parts(text: &str, now: usize) -> Vec<(&'static str, &'static str)> {
    let kinds = [("title", "Page "), ("text", "Now "), ("button", "Press "), ("field", "value ")];
    kinds
        .into_iter()
        .map(|(kind, word)| {
            let has = |n: usize| {
                text.match_indices(&format!("{word}{n}"))
                    .any(|(at, all)| !text[at + all.len()..].starts_with(|c: char| c.is_ascii_digit()))
            };
            (
                kind,
                if has(now) {
                    "true"
                } else if (0..now).any(has) {
                    "OLD"
                } else {
                    "neither"
                },
            )
        })
        .collect()
}

/// All of it as the page has it, any of it old, or nothing of the page at all: that must not pass for a page that isn't old.
pub(crate) fn outcome(parts: &[(&str, &str)]) -> &'static str {
    let any = |what: &str| parts.iter().any(|(_, how)| *how == what);
    match (any("OLD"), any("true"), any("neither")) {
        (true, ..) => "OLD",
        (_, true, false) => "true",
        (_, true, true) => "only a part, and that true",
        _ => "NOTHING",
    }
}

pub(crate) struct Rounds<'a> {
    pub(crate) t: &'a mut Trial,
    pub(crate) heard: &'a Heard,
    /// Counts up over all states, so no two pages say the same.
    pub(crate) n: usize,
    /// Where our server listens.
    pub(crate) port: u16,
    went: Went,
    /// How often each first look was what, by its state and browser.
    pub(crate) counts: BTreeMap<String, usize>,
}

impl Rounds<'_> {
    pub(crate) fn look(&mut self, browser: &str) -> String {
        self.t.engine.look(&call(), Some(browser), None, None).text
    }

    pub(crate) fn count(&mut self, name: &str, first: &[(&str, &str)]) {
        *self.counts.entry(format!("{name}: {}", outcome(first))).or_default() += 1;
    }

    /// Looks until everything is as the page has it, 8 s at most. Says how the first look was.
    fn reads(&mut self, name: &str, browser: &str, host: &str, proven: &str) {
        let from = clock::now();
        let text = self.look(browser);
        let took = clock::now().since(from);
        let first = parts(&text, self.n);
        self.count(&format!("{proven}{name}"), &first);
        let right = |p: &[(&str, &str)]| p.iter().all(|(_, how)| *how == "true");
        let place =
            text.lines().find(|l| l.trim_start().starts_with("page ")).unwrap_or("no page").trim().to_owned();
        let there = host.is_empty() || place.contains(host);
        println!(
            "RESULT {name}: first look {took:.0?}, true {}, {first:?}, address right {there}: {place}",
            right(&first)
        );
        if right(&first) && there {
            return;
        }
        println!("       {}", text.replace('\n', " / ").chars().take(700).collect::<String>());
        let mut looks = 1;
        while clock::now().since(from) < Duration::from_secs(8) {
            pause(250);
            looks += 1;
            let now = parts(&self.look(browser), self.n);
            if right(&now) {
                println!("RESULT {name}: true after {:.1?}, at look {looks}", clock::now().since(from));
                return;
            }
        }
        println!(
            "RESULT {name}: STILL not true after 8 s and {looks} looks: {:?}",
            parts(&self.look(browser), self.n)
        );
    }

    /// Nothing if the state is what it is called and the page has changed. Otherwise what goes before the round's name.
    fn proven(&self, state: &str, run: u32, changed: bool) -> String {
        let dark = state.starts_with("display off");
        let sight = out_of_sight(run);
        let why = if super::after::locked() {
            "the screen is locked".to_owned()
        } else if dark {
            if super::asleep() { String::new() } else { "the display is on".to_owned() }
        } else {
            match (state == "in sight", sight) {
                (true, Ok(how)) | (false, Err(how)) => how,
                _ => String::new(),
            }
        };
        match (why.is_empty(), changed) {
            (false, _) => format!("VOID, {why}: "),
            (true, false) => "the page itself hadn't changed yet: ".to_owned(),
            (true, true) => String::new(),
        }
    }

    fn round(&mut self, state: &str, browser: &str, run: u32) {
        let (who, name) = (short(browser), format!("{state}, {browser}"));
        self.n += 1;
        let (n, from) = (self.n, self.heard.lock().unwrap().len());
        say(who, &format!("set {n}"));
        let said = waits(self.heard, from, &format!("{who} Set {n} "), 5000);
        pause(400);
        let drew = waits(self.heard, from, &format!("{who} Drew {n}"), 0).is_some();
        println!(
            "RESULT {name}: the page says {said:?}, drew it {drew}, window: {:?}, {}",
            out_of_sight(run),
            super::state()
        );
        let proven = self.proven(state, run, said.is_some());
        self.reads(&name, browser, "", &proven);
        let mut step = |what: &str, step: Value, start: String| {
            let from = self.heard.lock().unwrap().len();
            let done = || self.heard.lock().unwrap().iter().skip(from).any(|l| l.starts_with(&start));
            self.t.act(&format!("{name}: {what}"), browser, &step, &done);
        };
        step("press", json!({"do": "click", "target": format!("Press {n}")}), format!("{who} Pressed {n}"));
        step("tick", json!({"do": "click", "target": "News"}), format!("{who} News "));
        step(
            "type",
            json!({"do": "type", "target": "Field", "text": format!("mine {n}")}),
            format!("{who} Field mine {n}"),
        );
        if let Err(seen) = out_of_sight(run) {
            println!("       after the steps: {seen}");
        }
    }

    /// The page goes to another website by itself.
    fn goes(&mut self, state: &str, browser: &str, run: u32) {
        let who = short(browser);
        self.n += 1;
        let (n, from) = (self.n, self.heard.lock().unwrap().len());
        say(who, &format!("go {n}"));
        let said = waits(self.heard, from, &format!("{who} Loaded {n} "), 8000);
        pause(400);
        let host = if self.went.insert_or_flip(who) { "localhost" } else { "127.0.0.1" };
        println!("RESULT {state}, {browser}, another website: the page says {said:?}");
        let proven = self.proven(state, run, said.is_some());
        self.reads(&format!("{state}, {browser}, another website"), browser, host, &proven);
    }
}

/// A window of another app over all of the screen.
pub(crate) fn cover(folder: &Path) {
    let _ = Command::new("pkill").args(["-x", "Cover"]).status();
    pause(500);
    let mut open = Command::new("open");
    open.arg(folder.join("Cover.app")).arg("--args").arg(folder.join("cover.pid"));
    assert!(open.status().unwrap().success());
}

pub(crate) fn uncover() {
    let _ = Command::new("pkill").args(["-x", "Cover"]).status();
    pause(1500);
}

pub(crate) fn all(t: &mut Trial, form: Form, heard: &Heard, folder: &Path, port: u16) {
    let runs = BROWSERS.map(|b| (b, pid(b)));
    println!("       {runs:?}, {}", state());
    let program = folder.join("cover");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cover.swift");
    assert!(
        Command::new("swiftc")
            .args(["-swift-version", "5", source, "-o"])
            .arg(&program)
            .status()
            .unwrap()
            .success()
    );
    form::bundle(folder, &program, "Cover");
    let mut rounds = Rounds { t, heard, n: 0, port, went: Went::default(), counts: BTreeMap::new() };

    for ((_, run), x) in runs.iter().zip([0.0, 480.0]) {
        behind::place(*run, x);
    }
    if std::env::var("ONLY_BUSY").is_ok() {
        super::busy::all(&mut rounds, &runs, folder);
        println!("\n==== counted");
        for (what, n) in &rounds.counts {
            println!("RESULT count {n}x {what}");
        }
        return;
    }
    many(&mut rounds, "in sight", &runs, &|| ());
    if std::env::var("ONLY_DARK").is_ok() {
        // macOS changes whether it locks only for whoever knows the account's password.
        sh("sysadminctl -screenLock off -password \"$WORD\"");
        super::dark::all(&mut rounds, &runs, folder);
        println!("\n==== counted");
        for (what, n) in &rounds.counts {
            println!("RESULT count {n}x {what}");
        }
        return;
    }
    // Its first kind needs the lock as the machine has it, and it switches that off itself behind it.
    super::after::all(&mut rounds, &runs, folder);
    super::dark::all(&mut rounds, &runs, folder);
    many(&mut rounds, "covered", &runs, &|| cover(folder));
    uncover();
    many(&mut rounds, "minimised", &runs, &|| {
        for (_, run) in &runs {
            behind::minimise(*run, CFBoolean::new(true));
        }
    });
    for (_, run) in &runs {
        behind::minimise(*run, CFBoolean::new(false));
    }
    pause(1500);
    let theirs = form.theirs.to_string();
    many(&mut rounds, "another app in full screen", &runs, &|| {
        if form.told_by(1).iter().any(|l| l == "full screen") {
            // It is there already, on a desktop of its own, and only has to be in front.
            let _ = Command::new("open").arg(folder.join("Someone.app")).status();
            return;
        }
        assert!(Command::new("kill").args(["-USR2", &theirs]).status().unwrap().success());
        form::wait("full screen", || form.told_by(1).iter().any(|l| l == "full screen").then_some(()));
    });
    drop(form);
    pause(2000);
    many(&mut rounds, "display off, nothing set to lock", &runs, &|| sh("pmset displaysleepnow"));
    sh("caffeinate -u -t 2");
    println!("\n==== first looks, counted");
    for (what, n) in &rounds.counts {
        println!("RESULT count {n}x {what}");
    }
    super::links::all(&mut rounds, folder);
}

fn many(rounds: &mut Rounds<'_>, state: &str, runs: &[(&str, u32)], hides: &dyn Fn()) {
    println!("\n==== {state}");
    hides();
    pause(4000);
    for _ in 0..ROUNDS {
        for (browser, run) in runs {
            let seen = out_of_sight(*run).is_err();
            if seen && !["in sight", "display off, nothing set to lock"].contains(&state)
                || state == "display off, nothing set to lock" && !super::asleep()
            {
                println!("       {browser} was to be out of sight and isn't, so that is done again");
                hides();
                pause(4000);
            }
            rounds.round(state, browser, *run);
        }
    }
    for _ in 0..4 {
        for (browser, run) in runs {
            rounds.goes(state, browser, *run);
        }
    }
    rounds.t.table(state);
}

/// On which of the two websites each browser is.
#[derive(Default)]
struct Went(std::collections::BTreeSet<String>);

impl Went {
    /// True if it is on the second one now.
    fn insert_or_flip(&mut self, who: &str) -> bool {
        if self.0.remove(who) { false } else { self.0.insert(who.to_owned()) }
    }
}
