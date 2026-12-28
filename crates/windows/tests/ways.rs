//! Measure: who comes to the front after a click on each part of the taskbar, with nothing of ours in between.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::undocumented_unsafe_blocks, dead_code, missing_docs)]
use std::process::Command;
use std::time::{Duration, Instant};

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{HANDLE, POINT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;

mod person;
mod stage;
use person::{shown, switch_to};
use stage::{folder, open, wait};

windows_core::link!("ntdll.dll" "system" fn NtSuspendProcess(process: HANDLE) -> i32);
windows_core::link!("ntdll.dll" "system" fn NtResumeProcess(process: HANDLE) -> i32);

fn asked(spot: (i32, i32)) -> String {
    let began = Instant::now();
    let said = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let made = began.elapsed();
        let found = api.ElementFromPoint(POINT { x: spot.0, y: spot.1 }).and_then(|e| {
            Ok(format!(
                "id [{}] name [{}] class [{}]",
                e.CurrentAutomationId()?,
                e.CurrentName()?,
                e.CurrentClassName()?
            ))
        });
        format!("{found:?}, made in {made:?}")
    };
    format!("{said}, all in {:?}", began.elapsed())
}

#[test]
#[ignore = "opens windows and takes the front"]
fn ways() {
    let folder = folder("ways");
    let mut form = open(&folder, 0, "form");
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    std::fs::copy(folder.join("Someone.exe"), folder.join("Other.exe")).unwrap();
    form.apps.push(
        Command::new(folder.join("Other.exe")).arg(folder.join("other.txt")).arg("front").spawn().unwrap(),
    );
    let other = form.apps.last().unwrap().id();
    wait(&form.hands, "the third app", || person::if_shown(other.into()).is_some());
    println!("theirs {theirs}, lent {lent}, other {other}");
    let process = unsafe { OpenProcess(PROCESS_SUSPEND_RESUME, false, other) }.unwrap();
    let pass = |ms| std::thread::park_timeout(Duration::from_millis(ms));
    // Which button, how many clicks, whether that app hangs.
    let ways = [
        ("own, just given back", "Contract", 1, false),
        ("own, lent", "Contract", 1, false),
        ("another app", "Other", 1, false),
        ("another app that hangs", "Other", 1, true),
        ("an app that isn't running", "Microsoft Edge", 1, false),
        ("the clock, twice", "Clock", 2, false),
        ("the quick settings, twice", "Network", 2, false),
        ("the start button, twice", "Start", 2, false),
        ("an empty place", "", 1, false),
    ];
    for n in 0..5 {
        for (what, button, clicks, hangs) in ways {
            // Edge needs long to go away.
            if button == "Microsoft Edge" && n > 1 {
                continue;
            }
            for app in [lent, u64::from(other)] {
                person::put_back(shown(app));
            }
            for app in [theirs, lent] {
                wait(&form.hands, "the app in front", || {
                    switch_to(shown(app));
                    form.front() == Some(app)
                });
                pass(300);
            }
            let spot =
                if button.is_empty() { person::beside_the_apps() } else { person::on_the_taskbar(button) };
            if hangs {
                unsafe { NtSuspendProcess(process) };
            }
            if what == "own, just given back" {
                switch_to(shown(theirs));
                pass(3);
            }
            let (began, mut last, mut came, mut said) =
                (Instant::now(), String::new(), Vec::new(), Vec::new());
            let mut left = clicks;
            while began.elapsed() < Duration::from_millis(3500) {
                if left > 0 && began.elapsed() >= Duration::from_millis(900 * (clicks - left)) {
                    left -= 1;
                    person::click(spot);
                    said.push(std::thread::spawn(move || asked(spot)));
                }
                let app = match form.front() {
                    Some(app) if app == lent => "LENT".into(),
                    Some(app) if app == theirs => "THEIRS".into(),
                    Some(app) if app == u64::from(other) => "OTHER".into(),
                    app => format!("{app:?} {}", person::kind_in_front()),
                };
                if app != last {
                    came.push(format!("{:.1} {app}", began.elapsed().as_secs_f64() * 1000.0));
                    last = app;
                }
                std::thread::yield_now();
            }
            if hangs {
                unsafe { NtResumeProcess(process) };
            }
            println!(
                "WAY {n} {what}: {}; the lent app is put away: {}",
                came.join(" > "),
                person::minimised(shown(lent))
            );
            for s in said {
                println!("    {}", s.join().unwrap_or_else(|_| "failed".into()));
            }
            if button == "Microsoft Edge" {
                let _ = Command::new("taskkill").args(["/f", "/im", "msedge.exe"]).output();
                pass(1500);
            }
        }
    }
}
