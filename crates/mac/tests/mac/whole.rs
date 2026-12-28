//! The whole order of the windows before and after a step that comes forward, with ours between the person's. It measures and judges
//! nothing: each result is a line that begins with ORDER.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;
mod placed;
mod who;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use serde_json::{Value, json};

static LENT: AtomicUsize = AtomicUsize::new(0);

struct Nobody;

impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::No
    }
}

fn call() -> Call<'static> {
    Call { caller: who::agent(1), person: &Nobody, cancelled: &|| false }
}

/// Whose windows lie how, from the front to the back: T the person's app, O ours, F Finder. To get there, their app or ours opens
/// a second window first, and then these are brought forward one after another, each with its top window only.
struct Case {
    want: &'static str,
    second: bool,
    ours: bool,
    bring: &'static str,
}

const fn case(want: &'static str, second: bool, ours: bool, bring: &'static str) -> Case {
    Case { want, second, ours, bring }
}

/// Those without Finder come first: its window stays once it is there.
const CASES: [Case; 7] = [
    case("TOT", true, false, "OT"),
    case("TTO", true, false, ""),
    case("TOF", false, false, "FOT"),
    case("TFTO", true, false, "FT"),
    case("TFOT", true, false, "OFT"),
    case("TOFT", true, false, "FOT"),
    case("TOFO", false, true, "FOT"),
];

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-whole-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        form::build(&folder);
        let mut failed = 0;
        for (n, case) in CASES.iter().enumerate() {
            for (k, (how, step)) in steps().into_iter().enumerate() {
                let tried = || once(&folder, n * 3 + k, case, how, &step);
                failed += usize::from(catch_unwind(AssertUnwindSafe(tried)).is_err());
            }
        }
        let lent = LENT.load(SeqCst);
        failed += usize::from(lent < 20);
        println!(
            "{} the whole order was measured, lent {lent} times",
            if failed == 0 { "ok    " } else { "FAILED" }
        );
        let _ = std::fs::remove_dir_all(&folder);
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}

fn steps() -> [(&'static str, Value); 3] {
    [
        ("key", json!([{"do": "press", "target": "cmd+s"}])),
        ("menu", json!([{"do": "menu", "target": "File > Save"}])),
        ("list", json!([{"do": "choose", "target": "Quick", "text": "Business"}])),
    ]
}

fn bring(pid: u32) {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32).unwrap();
    // macOS lets a request pass now and then.
    let mut asked = 0;
    form::wait("it in front, with its window", || {
        if asked % 20 == 0 {
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
        asked += 1;
        (form::front() == Some(pid) && form::lying().first().is_some_and(|w| w.1 == pid)).then_some(())
    });
    std::thread::park_timeout(Duration::from_millis(200));
}

fn once(folder: &Path, n: usize, case: &Case, how: &str, step: &Value) {
    // It starts again by itself, without the windows of the case before.
    let _ = Command::new("pkill").args(["-KILL", "-x", "Finder"]).status();
    std::thread::park_timeout(Duration::from_millis(2500));
    let form = form::open(folder, n);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    for (_, pid, which) in
        [(case.second, form.theirs, 1), (case.ours, form.run, 0)].into_iter().filter(|(asked, ..)| *asked)
    {
        assert!(Command::new("kill").args(["-USR1", &pid.to_string()]).status().unwrap().success());
        let told = || if which == 0 { form.told() } else { form.told_by(which) };
        let there = || told().iter().any(|t| t == "two windows").then_some(());
        form::wait("two windows", there);
    }
    if case.ours {
        placed::in_use(form.run, "Contract");
    }
    engine.look(&call(), Some("Contract"), None, None);
    let used = engine.act(&call(), "Contract", &json!([{"do": "click", "target": "News"}]));
    assert!(!used.failed, "nothing of ours is used: {}", used.text);
    let mut finder = 0;
    for who in case.bring.chars() {
        match who {
            'F' => {
                assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
                finder = form::wait("Finder with its window", || {
                    form::front().filter(|f| {
                        ![form.run, form.theirs].contains(f)
                            && form::lying().first().is_some_and(|w| w.1 == *f)
                    })
                });
                std::thread::park_timeout(Duration::from_millis(300));
            }
            'O' => bring(form.run),
            _ => bring(form.theirs),
        }
    }
    std::thread::park_timeout(Duration::from_millis(700));
    let whose = |all: &[(u32, u32)]| -> String {
        let letter = |pid| match pid {
            p if p == form.theirs => 'T',
            p if p == form.run => 'O',
            p if p == finder => 'F',
            _ => '?',
        };
        all.iter().map(|w| letter(w.1)).collect()
    };
    for round in 1..=2 {
        let before = form::lying();
        let was = whose(&before);
        // What lies below those that were put there says nothing against it.
        let below = was.strip_prefix(case.want).is_some_and(|rest| rest.chars().all(|w| "?F".contains(w)));
        if !below {
            println!("ORDER {} {how} {round}: not tried, they lie {was}", case.want);
            return;
        }
        let keys = form.told_by(1).len();
        let out = engine.act(&call(), "Contract", step);
        LENT.fetch_add(out.borrowed.len(), SeqCst);
        let (from, mut last, mut settled) = (clock::now(), Vec::new(), Duration::ZERO);
        while clock::now().since(from) < Duration::from_millis(1500) {
            let now = form::lying();
            if now != last {
                (last, settled) = (now, clock::now().since(from));
            }
            std::thread::park_timeout(Duration::from_millis(5));
        }
        let place =
            |w: &(u32, u32)| before.iter().position(|b| b == w).map_or("new".into(), |p| (p + 1).to_string());
        let places: Vec<String> = last.iter().map(place).collect();
        let told = form.told_by(1).split_off(keys);
        println!(
            "ORDER {} {how} {round}: {}, after it {} with those that were {}, since {settled:.0?}, lent {} times, in front theirs {}, their app was told {told:?}, {:?} {}",
            case.want,
            if last == before { "as before" } else { "CHANGED" },
            whose(&last),
            places.join(" "),
            out.borrowed.len(),
            form::front() == Some(form.theirs),
            out.receipts,
            if out.receipts.is_empty() { &out.text } else { "" },
        );
    }
}
