//! "Edit > Select All" ten times from behind someone else's app: how often it was done, how long the front was lent for it, and what
//! took the time meanwhile. A trial that compares two versions, so nothing here is red.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#[allow(dead_code)]
mod form;
#[allow(dead_code)]
mod photos;
mod timed;

use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use engine::rules::{Caller, What, Where, Whose};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, front, helper};
use objc2::MainThreadMarker;
use photos::{Person, allows};
use serde_json::json;

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let apps = std::env::temp_dir().join(format!("thirdhand-item-{}", std::process::id()));
        std::fs::create_dir_all(&apps).unwrap();
        form::build(&apps);
        for (n, browser) in ["Google Chrome"].into_iter().enumerate() {
            tries(browser, &apps, n);
        }
        println!("ok    it ran");
        std::process::exit(0);
    });
    front::turn(main);
}

fn tries(browser: &'static str, apps: &Path, n: usize) {
    let (got, wants) = (Arc::<Mutex<Vec<String>>>::default(), photos::Wants::default());
    *wants.lock().unwrap() = "menu";
    let address = format!("http://127.0.0.1:{}/", photos::serve(&got, &wants));
    let mut open = Command::new("open");
    open.args(["-g", "-a", browser]);
    if browser == "Safari" {
        open.arg(&address);
    } else {
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", apps.join("profile").display())).arg(&address);
    }
    assert!(open.status().unwrap().success());
    let _form = form::open(apps, n);
    let someone = apps.join("Someone.app");
    let theirs = || {
        let _ = Command::new("open").arg(&someone).status();
        std::thread::park_timeout(Duration::from_secs(2));
    };
    let kept = vec![
        allows("apps", None, Where::AnyApp),
        allows("sites", None, Where::AnySite),
        allows("unclear", Some(What::Unclear), Where::AnySite),
    ];
    let agent = Some(Whose::Agent("tests".into(), "one".into()));
    let caller = Caller { kept, agent, ..Caller::default() };
    let engine = Engine::new(Arc::new(timed::Timed(Arc::new(Mac::default()))), Limits::default());
    let person = Person { yes: AtomicBool::new(true), asked: Mutex::default() };
    std::thread::park_timeout(Duration::from_secs(8));
    // Which of the two comes first is swapped from block to block.
    let mut all = [("quiet", "menu"), ("busy", "busy")];
    if std::env::var("THIRDHAND_BLOCK").unwrap().parse::<u32>().unwrap() % 2 == 1 {
        all.reverse();
    }
    for (windows, mode) in all {
        *wants.lock().unwrap() = mode;
        theirs();
        // A page that has only just come in sight counts after 3 s.
        std::thread::park_timeout(Duration::from_secs(4));
        let (mut done, mut had) = (0, 0);
        for n in 1..=5 {
            got.lock().unwrap().clear();
            timed::told();
            let call = Call { caller: caller.clone(), person: &person, cancelled: &|| false };
            let step = json!([{"do": "menu", "target": "Edit > Select All"}]);
            let out = engine.act(&call, browser, &step);
            let lent: Vec<_> = out.borrowed.iter().map(|b| b.took).collect();
            println!(
                "       TRY {browser}, {windows}, try {n}: failed {}, lent for {lent:.0?}, in front: {:?}",
                out.failed,
                timed::told()
            );
            println!("       {:?}", out.receipts);
            // Then nothing that follows says anything, and a hosted Mac is waited for by others.
            if out.text.contains("busy at the computer") {
                println!("FAILED: a key is held");
                std::process::exit(1);
            }
            // The page can be late to say so, as it is held up again and again and the machine is slow. What came is waited for up to
            // 5 s, and for a second or two in any case: else it would be counted for the next try.
            let from = Instant::now();
            let least = Duration::from_secs(if out.failed { 2 } else { 1 });
            let mut came = None;
            while from.elapsed() < least
                || !out.failed && came.is_none() && from.elapsed() < Duration::from_secs(5)
            {
                std::thread::park_timeout(Duration::from_millis(10));
                if came.is_none() && !got.lock().unwrap().is_empty() {
                    came = Some(from.elapsed());
                }
            }
            let all = got.lock().unwrap().clone();
            let has = !all.is_empty();
            println!(
                "       PAGE {browser}, {windows}, try {n}: had it {} times, first after {came:.0?}: {all:?}",
                all.len()
            );
            if has == out.failed {
                println!(
                    "       NEVER ALLOWED {browser}, {windows}, try {n}: failed {}, and the page had it {has}",
                    out.failed
                );
            }
            done += usize::from(!out.failed);
            had += usize::from(has);
        }
        println!(
            "       SUM {browser}, {windows}: {done} of 5 said to be done, and the page had it {had} times"
        );
    }
}
