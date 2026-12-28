//! Real apps that say only in front where their cursor is: one key each time, watched from outside.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::undocumented_unsafe_blocks, clippy::print_stdout, dead_code)]
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

use hands::contract::Stage as _;
use serde_json::json;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

mod person;
mod stage;

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}
fn all() -> Vec<(isize, String)> {
    let (mut last, mut found) = (None, Vec::new());
    while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
        let mut b = [0u16; 200];
        let n = unsafe { GetWindowTextW(next, &mut b) };
        if n > 0 && unsafe { IsWindowVisible(next) }.as_bool() {
            found.push((next.0 as isize, String::from_utf16_lossy(&b[..n as usize])));
        }
        last = Some(next);
    }
    found
}
/// When the app came in front, when it had a control with the focus, and when the front was another's again, all from the
/// moment it came.
fn watch(app: isize) -> (Arc<AtomicBool>, std::thread::JoinHandle<Vec<(f64, Option<f64>)>>) {
    let on = Arc::new(AtomicBool::new(true));
    let goes = Arc::clone(&on);
    let eyes = std::thread::spawn(move || {
        let window = HWND(app as _);
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        let (mut came, mut said, mut lent) = (None::<Instant>, None, Vec::new());
        let ms = |from: Instant| from.elapsed().as_secs_f64() * 1000.0;
        while goes.load(SeqCst) {
            let there = unsafe { GetForegroundWindow() } == window;
            match came {
                None if there => (came, said) = (Some(Instant::now()), None),
                Some(from) if !there => {
                    lent.push((ms(from), said));
                    came = None;
                }
                Some(from) if said.is_none() => {
                    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                    let ok = unsafe { GetGUIThreadInfo(thread, &mut i) }.is_ok();
                    if ok && !i.hwndFocus.is_invalid() {
                        said = Some(ms(from));
                    }
                }
                _ => std::hint::spin_loop(),
            }
        }
        lent
    });
    (on, eyes)
}


/// Ctrl+S as the first thing ever done in an app that was never in front.
#[test]
#[ignore = "opens windows and takes the front"]
fn save_first() {
    let folder = stage::folder("real");
    let form = stage::open(&folder, 0, "");
    let someone = person::shown(form.front().unwrap());
    unsafe { SetWindowPos(someone, None, 600, 400, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    pause(1000);
    let script = std::env::current_dir().unwrap().join("../../probe/save.ps1");
    let saver = folder.join("Saver.exe");
    let made = Command::new("powershell").args(["-ExecutionPolicy", "Bypass", "-File"]).arg(&script).arg(&saver).status().unwrap();
    assert!(made.success() && saver.exists(), "the form wasn't built");
    for (kind, before) in [("field", "used"), ("nothing", "used"), ("field", "never"), ("nothing", "never")] {
        for n in 0..6 {
            let title = format!("Saver {kind} {before} {n}");
            // The agent comes before the app does, so that the window is one that came since.
            let (engine, call) = stage::at_full();
            let mut app = Command::new(&saver).args([&title, kind, before]).spawn().unwrap();
            let end = Instant::now() + Duration::from_secs(20);
            let find = || all().into_iter().find(|(_, name)| name.starts_with(&title)).map(|w| w.0);
            while find().is_none() && Instant::now() < end { pause(50) }
            let Some(window) = find() else { println!("{title}: no window came"); let _ = app.kill(); continue };
            let mut never = true;
            let still = Instant::now();
            while still.elapsed() < Duration::from_millis(1200) {
                never &= unsafe { GetForegroundWindow() }.0 as isize != window;
                pause(5);
            }
            if unsafe { GetForegroundWindow() } != someone { person::switch_to(someone); person::click_in(someone); pause(1000) }
            let run = person::run_of(HWND(window as _)).unwrap();
            let name = {
                use hands::Hands as _;
                form.hands.apps().into_iter().find(|a| a.run == run).map(|a| a.name)
            };
            let Some(name) = name else { println!("{title}: it isn't listed"); let _ = app.kill(); continue };
            if before == "used" {
            let used = engine.act(&call, &name, &json!([{ "do": "click", "target": "Mark" }])).text;
            println!("USED {kind} {n}: never in front {}: {}", unsafe { GetForegroundWindow() }.0 as isize != window, used.lines().take(2).collect::<Vec<_>>().join(" | "));
            pause(300);
            }
            let count = |t: &str| t.split(|c: char| !c.is_ascii_digit()).filter(|d| !d.is_empty()).skip(1).map(|d| d.parse::<usize>().unwrap()).sum::<usize>();
            let mut heard = 0;
            for key in ["ctrl+s", "down", "right", "ctrl+s"] {
                let (on, eyes) = watch(window);
                let out = engine.act(&call, &name, &json!([{ "do": "press", "target": key }])).text;
                pause(150);
                on.store(false, SeqCst);
                let lent = eyes.join().unwrap();
                let now = all().into_iter().find(|w| w.0 == window).map(|w| w.1).unwrap_or_default();
                let back = unsafe { GetForegroundWindow() } == someone;
                println!("KEY {key} | {kind} | {before} | {n}: arrived {}, never in front {never}, title now {now:?}, (lent ms, cursor said after ms) {lent:.1?}, theirs back {back}: {}", count(&now) > heard, out.lines().take(2).collect::<Vec<_>>().join(" | "));
                heard = count(&now);
            }
            let _ = app.kill();
            let _ = app.wait();
        }
    }
}
