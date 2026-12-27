//! One opening of Chrome, as an agent would ask for it. It opens a window, so it runs on hosted machines only.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::{Action, Hands, LONGEST_CALL, View};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;

/// A line with the time in seconds since 1970, so that it can be laid beside what others saw.
fn say(what: &str) {
    println!("{:.4} {what}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64());
}

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens Chrome. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens a browser: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let ok = std::panic::catch_unwind(open).is_ok();
        std::process::exit(i32::from(!ok));
    });
    front::turn(main);
}

fn open() {
    std::thread::park_timeout(Duration::from_millis(300));
    let mac = Mac::default();
    let app = mac.find("Google Chrome").expect("Chrome is installed");
    assert!(!app.running, "it is running already");
    let mut last = front::now();
    let nothing = View::default();
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let case = Case {
        app,
        action: Action::Start(None),
        view: &nothing,
        marked: false,
        stood: false,
        now: clock::now(),
    };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    say(&format!("open it; the record: {last:?}"));
    let done = mac.act(permit, clock::now() + LONGEST_CALL);
    say(&format!("answered {done:?}"));
    let end = clock::now() + Duration::from_secs(13);
    while clock::now() < end {
        let now = front::now();
        if now != last {
            say(&format!("the record: {now:?}"));
            last = now;
        }
        std::thread::park_timeout(Duration::from_millis(5));
    }
    say("the end");
}
