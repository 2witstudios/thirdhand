//! A page that moves the cursor just as an agent presses a key: where the key goes, and whether the agent hears of it. The page is busy for
//! a moment and then has the cursor in another field, as in the count on Windows. What the page itself writes down says where each key went.
//! It opens windows and takes the front, so it runs on machines nobody is using: `cargo test -p mac-hands --test moved -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// Only a little of it is used here.
#[allow(dead_code)]
mod form;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits, Outcome};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use serde_json::json;

/// What is typed into "Name" says after how many ms the page is busy, for how long, and where it puts the cursor then.
const PAGE: &str = "<!doctype html><title>Moves</title><form id=own><input aria-label=Name></form>
<input aria-label=Second><form id=other action=/sent><input aria-label=Third></form><input type=password aria-label=Secret><script>
const all = document.querySelectorAll('input'), name = all[0], at = () => Math.round(performance.now());
const say = what => fetch('/said ' + what, { method: 'POST', keepalive: true });
let round = 0;
name.addEventListener('input', () => {
  const [, n, after, busy, to] = name.value.match(/^(\\d+) (\\d+) (\\d+) (\\w+);$/) || [];
  if (!n || n == round) return;
  round = n;
  say(n + ' begins ' + at());
  setTimeout(() => {
    const end = performance.now() + +busy;
    while (performance.now() < end);
    [...all].find(i => i.ariaLabel == to).focus();
    say(n + ' moved ' + at());
  }, +after);
});
addEventListener('keydown', e => { if (round) say(round + ' key ' + at() + ' ' + e.target.ariaLabel); }, true);
addEventListener('input', e => { if (round && !name.value.endsWith(';') || e.target != name) say(round + ' in ' + at() + ' ' + e.target.ariaLabel); });
own.onsubmit = e => { e.preventDefault(); say(round + ' in ' + at() + ' Name'); };
other.onsubmit = () => say(round + ' in ' + at() + ' Third');
</script>";
const SENT: &str = "<!doctype html><title>Sent</title><p>It went</p>";
/// As in the count on Windows.
const EVENLY: usize = 1200;
const BUSY: [usize; 3] = [40, 80, 150];
/// What the agent hears of it, in the engine's words.
const TOLD: [&str; 3] =
    ["in another field after it", "It can have sent another form", "may have gone into a password field"];

/// What the page said, in order.
static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Nobody is there to answer.
struct Nobody;

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::No
    }
}

fn call() -> Call<'static> {
    Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false }
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut to in at.incoming().flatten() {
            std::thread::spawn(move || {
                let mut asked = String::new();
                let _ = BufReader::new(&to).read_line(&mut asked);
                if let Some((_, what)) = asked.split_once("/said%20") {
                    let what = what.split(" HTTP").next().unwrap_or_default().replace("%20", " ");
                    HEARD.lock().unwrap().push(what);
                }
                let text = if asked.contains("/sent") { SENT } else { PAGE };
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
                let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
            });
        }
    });
    port
}

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-moved-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let port = serve();
        let failed = ["Google Chrome", "Safari"].into_iter().filter(|browser| {
            let ok = catch_unwind(AssertUnwindSafe(|| tries(browser, &folder, port))).is_ok();
            println!("{} {browser}", if ok { "ok    " } else { "FAILED" });
            let _ = Command::new("pkill").args(["-KILL", "-x", browser]).status();
            pause(2000);
            !ok
        });
        std::process::exit(i32::from(failed.count() > 0));
    });
    front::turn(main);
}

/// What became of the keys of a row.
#[derive(Default, Debug)]
struct Count {
    /// Rounds in which the cursor moved.
    moved: usize,
    /// Keys that arrived where they were meant to, and how many of these the agent was warned of all the same.
    right: usize,
    warned: usize,
    /// Keys that did what they do in the field the cursor had gone to, by whether the agent heard of it.
    told: usize,
    untold: usize,
    /// Rounds in which no key arrived.
    none: usize,
}

struct Trial {
    browser: &'static str,
    address: String,
    folder: std::path::PathBuf,
    engine: Engine,
    round: usize,
    /// How long after "Name" was filled the key arrived, in ms, where the page wasn't busy.
    takes: Vec<usize>,
}

fn tries(browser: &'static str, folder: &Path, port: u16) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let (address, folder) = (format!("http://127.0.0.1:{port}/"), folder.to_owned());
    let mut t = Trial {
        browser,
        address,
        folder,
        engine,
        round: 1000 * usize::from(browser == "Safari"),
        takes: Vec::new(),
    };
    t.opens();
    let rounds = |name, usual| std::env::var(name).map_or(usual, |n| n.parse().unwrap());
    // How long the key takes, with a page that keeps still until long after it.
    let mut still = Count::default();
    for key in ["z", "return"] {
        for _ in 0..7 {
            t.goes(key, "Second", 3000, 0, false, &mut still);
        }
        println!("STILL {browser}, {key}: {still:?}");
    }
    // Safari doesn't say where the cursor is, so no letter goes there, and Return doesn't either (docs/known-limits.md). So its rows show nothing
    // of what the agent hears. Once a key does arrive they have to be judged as Chrome's are, and the limits are out of date.
    let safari = browser == "Safari";
    let arrives = |count: &Count| {
        assert!(count.right + count.elsewhere() == 0, "keys arrive in Safari now: judge its rows")
    };
    assert!(safari || t.takes.len() > 9, "no key arrived in a page that keeps still");
    assert_eq!(still.elsewhere(), 0, "a key went elsewhere on a page that keeps still");
    if safari {
        arrives(&still);
    }
    let (mut untold, mut second) = (0, Count::default());
    let (aimed, evenly) = (rounds("THIRDHAND_AIMED", 24), rounds("THIRDHAND_EVENLY", 0));
    for (key, to) in [("z", "Second"), ("z", "Secret"), ("return", "Third")] {
        for behind in [false, true] {
            let mut count = Count::default();
            for n in 0..aimed {
                let busy = BUSY[n % 3];
                let mut last = t.takes[t.takes.len().saturating_sub(9)..].to_vec();
                last.sort_unstable();
                // The key is to arrive while the page is busy, from its first moment to its last.
                let into = busy * (n / 3 % 8) / 8;
                t.goes(
                    key,
                    to,
                    last.get(last.len() / 2).unwrap_or(&60).saturating_sub(into),
                    busy,
                    behind,
                    &mut count,
                );
            }
            println!("AIMED {browser}, {key} and the cursor goes to {to}, behind {behind}: {count:?}");
            if to == "Second" {
                (second.told, second.untold) = (second.told + count.told, second.untold + count.untold);
            } else {
                untold += count.untold;
            }
            assert!(count.moved * 2 > aimed, "the cursor hardly moved, so this shows nothing");
            // Of 48 at least 37 did, and of 24 at least 19 (runs 52788969211, 52793994660 and 52812630353).
            if safari {
                arrives(&count);
            } else {
                assert!(
                    count.elsewhere() * 2 >= aimed,
                    "too few keys landed in the other field, so this shows nothing"
                );
            }
        }
    }
    // Chrome can still name the field where the cursor was when the letter shows in the other one, where the agent sees it: 20 of 334, and one
    // more look at once didn't help (run 52793994660). For a password field and a form none is let pass.
    assert!(
        second.untold * 4 <= second.elsewhere(),
        "too many letters went elsewhere and the agent wasn't told"
    );
    if evenly > 0 {
        let mut count = Count::default();
        for n in 0..evenly {
            // In no order.
            let after = (n * 7919 % evenly) * EVENLY / evenly;
            t.goes("z", "Secret", after, BUSY[n % 3], false, &mut count);
        }
        println!("EVENLY {browser}, over {EVENLY} ms: {count:?}");
        untold += count.untold;
    }
    assert_eq!(untold, 0, "keys went elsewhere and the agent wasn't told");
}

impl Count {
    /// Keys that did what they do in the other field.
    fn elsewhere(&self) -> usize {
        self.told + self.untold
    }
}

impl Trial {
    fn opens(&self) {
        let mut open = Command::new("open");
        open.args(["-a", self.browser]);
        if self.browser != "Safari" {
            let profile = format!("--user-data-dir={}", self.folder.join("profile").display());
            open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check", &profile]);
        }
        assert!(open.arg(&self.address).status().unwrap().success());
        self.there();
    }

    /// Until the page is told.
    fn there(&self) {
        let from = clock::now();
        loop {
            let look = self.engine.look(&call(), Some(self.browser), None, None);
            if look.text.contains("\"Secret\"") {
                return;
            }
            assert!(clock::now().since(from) < Duration::from_secs(40), "no page: {}", look.text);
            pause(200);
        }
    }

    fn act(&self, steps: &serde_json::Value) -> Outcome {
        self.engine.act(&call(), self.browser, steps)
    }

    /// Gives an app the front as it is.
    fn fronts(&self, name: &str) {
        let pids = Command::new("pgrep").args(["-x", name]).output().unwrap();
        let pid = String::from_utf8_lossy(&pids.stdout).lines().next().and_then(|l| l.trim().parse().ok());
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid.expect("not running"));
        app.expect("not known").activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
        pause(300);
    }

    /// One round: what the page wrote down of it decides.
    fn goes(&mut self, key: &str, to: &str, after: usize, busy: usize, behind: bool, count: &mut Count) {
        self.round += 1;
        let n = self.round;
        self.fronts(if behind { "Finder" } else { self.browser });
        let spec = format!("{n} {after} {busy} {to};");
        let steps = json!([{"do": "click", "target": "Name"}, {"do": "type", "target": "Name", "text": spec}, {"do": "press", "target": key}]);
        let out = self.act(&steps);
        let mut said = BTreeMap::new();
        let end = clock::now() + Duration::from_millis(after as u64 + busy as u64 + 1500);
        loop {
            for line in HEARD.lock().unwrap().iter() {
                let mut parts = line.split(' ');
                if parts.next().and_then(|p| p.parse().ok()) == Some(n) {
                    let (what, at) = (parts.next().unwrap(), parts.next().unwrap().parse::<usize>().unwrap());
                    said.entry(what.to_owned()).or_insert((at, parts.collect::<Vec<_>>().join(" ")));
                }
            }
            if said.contains_key("moved") && said.contains_key("in") || clock::now() > end {
                break;
            }
            pause(20);
        }
        let told = TOLD.iter().any(|words| out.text.contains(words));
        let (begins, moved, key_, into) =
            (said.get("begins"), said.get("moved"), said.get("key"), said.get("in"));
        count.moved += usize::from(moved.is_some());
        match into.map(|(_, field)| field.as_str()) {
            Some("Name") => (count.right, count.warned) = (count.right + 1, count.warned + usize::from(told)),
            Some(_) if told => count.told += 1,
            Some(_) => count.untold += 1,
            None => count.none += 1,
        }
        // A key that waited for a busy page came later than it was sent.
        if let (Some(begins), Some(key), Some(moved)) = (begins, key_, moved)
            && key.0 + busy < moved.0
        {
            self.takes.push(key.0 - begins.0);
        }
        let step =
            out.text.lines().find(|l| l.starts_with("3. ") || l.contains("press")).unwrap_or(&out.text);
        println!(
            "       {n}: {key} after {after} busy {busy} to {to}, behind {behind}: {said:?}, told {told}: {step}"
        );
        if !told && into.is_none_or(|(_, field)| field != "Name") || n % 1000 < 3 || n % 1000 == 9 {
            println!("{}", out.text.lines().map(|l| format!("          {l}\n")).collect::<String>());
        }
        // A form that went took the page along.
        if into.is_some_and(|(_, field)| field == "Third") {
            pause(300);
            self.opens();
        }
    }
}
