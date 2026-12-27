//! One opening of Chrome, as an agent would ask for it. It opens a window, so it runs on hosted machines only.
//! With `WAY` and `THEIRS` set, someone types into the app with that process number meanwhile, and the front is asked
//! back in one of several ways.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::{Action, Hands, LONGEST_CALL, View};
use mac_hands::{Mac, clock, front, quirks};
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_core_graphics::{CGEvent, CGEventTapLocation};
use objc2_foundation::{NSArray, NSString, NSURL};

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
        let ok = std::panic::catch_unwind(|| match std::env::var("WAY") {
            Ok(way) => typing(&way),
            Err(_) => open(),
        }).is_ok();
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
        gone: &[],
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

/// Has the hands start Chrome, or open a file in it.
fn start(mac: &Mac, file: Option<String>) {
    let app = mac.find("Google Chrome").expect("Chrome is installed");
    let nothing = View::default();
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let action = Action::Start(file);
    let case = Case { app, action, view: &nothing, marked: false, stood: false, gone: &[], now: clock::now() };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    say(&format!("answered {:?}", mac.act(permit, clock::now() + LONGEST_CALL)));
}

/// Starts Chrome without a window. The hands can't: they give an app no arguments.
fn start_without_window() {
    let app = NSURL::fileURLWithPath(&NSString::from_str("/Applications/Google Chrome.app"));
    let how = NSWorkspaceOpenConfiguration::configuration();
    how.setActivates(false);
    how.setArguments(&NSArray::from_retained_slice(&[NSString::from_str("--no-startup-window")]));
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(&app, &how, None);
}

/// Chrome, once it runs.
fn chrome(mac: &Mac) -> Option<u64> {
    mac.find("Google Chrome").filter(|a| a.running).map(|a| a.run)
}

fn process(run: u64) -> Option<objc2::rc::Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(i32::try_from(run).ok()?)
}

fn typing(way: &str) {
    static SENT: AtomicU32 = AtomicU32::new(0);
    let theirs: u64 = std::env::var("THEIRS").unwrap().parse().unwrap();
    let nap = |ms| std::thread::park_timeout(Duration::from_millis(ms));
    nap(300);
    std::thread::spawn(move || {
        loop {
            for down in [true, false] {
                let key = CGEvent::new_keyboard_event(None, 0, down).unwrap();
                CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&key));
                nap(5);
            }
            SENT.fetch_add(1, SeqCst);
            nap(50);
        }
    });
    nap(600);
    let mac = Mac::default();
    let mut last = front::now();
    assert_eq!(last.app, Some(theirs), "the person's app is not in front");
    say(&format!("open it; keys sent before: {}", SENT.load(SeqCst)));
    let late = way == "window later";
    if late { start_without_window() } else { start(&mac, None) }
    let (mut run, mut asked, mut since, mut finished) = (None, 0, None, false);
    let end = clock::now() + Duration::from_secs(12);
    while clock::now() < end {
        run = run.or_else(|| chrome(&mac));
        if !finished && run.and_then(process).is_some_and(|p| p.isFinishedLaunching()) {
            finished = true;
            say("it has finished starting");
            if late {
                nap(100);
                say("open its window");
                start(&mac, Some(std::env::var("PAGE").unwrap()));
            }
        }
        let now = front::now();
        if now != last {
            say(&format!("the record: {now:?}"));
            last = now;
        }
        if run.is_some() && now.app == run {
            let at = *since.get_or_insert_with(clock::now);
            let long = clock::now().since(at) >= Duration::from_millis(100);
            let again = way == "activate again" || way == "SkyLight again" || way == "SkyLight after 100 ms" && long;
            if asked == 0 || again {
                // The hands have asked once themselves, unless they took it for Chrome's own doing.
                if way.starts_with("SkyLight") && (way == "SkyLight again" || long) {
                    quirks::bring_without_windows(theirs);
                } else if let Some(app) = process(theirs) {
                    app.activateWithOptions(NSApplicationActivationOptions::empty());
                }
                asked += 1;
                if asked <= 3 {
                    say(&format!("asked back, {asked}"));
                }
            }
        } else if since.take().is_some() {
            say(&format!("not in front any more; asked {asked} times"));
            asked = 0;
        }
        nap(if asked > 0 { 10 } else { 2 });
    }
    say(&format!("the end; keys sent: {}", SENT.load(SeqCst)));
}
