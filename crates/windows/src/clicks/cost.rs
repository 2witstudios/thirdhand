//! How late the pointer's moves arrive, with nobody asking for them and with us doing so.
#![allow(clippy::unwrap_used, clippy::disallowed_methods, unsafe_code, clippy::undocumented_unsafe_blocks)]
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

fn one(n: i32) -> Option<(Duration, Duration)> {
    unsafe {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
        let d = if n % 2 == 0 { 3 } else { -3 };
        let mi = MOUSEINPUT { dx: d, dy: 0, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() };
        let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
        let from = Instant::now();
        SendInput(&[i], size_of::<INPUT>() as i32);
        let sent = from.elapsed();
        while from.elapsed() < Duration::from_millis(200) {
            if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { continue; }
            DispatchMessageW(&m);
            if m.message == WM_MOUSEMOVE { return Some((sent, from.elapsed())); }
        }
        None
    }
}
fn say(what: &str, all: &[Option<(Duration, Duration)>]) {
    for (k, pick) in [("to pass", 0), ("to arrive", 1)] {
        let mut t: Vec<f64> = all.iter().flatten().map(|t| if pick == 0 { t.0 } else { t.1 }.as_secs_f64() * 1000.0).collect();
        t.sort_by(f64::total_cmp);
        if t.is_empty() { println!("{what}, {k}: none"); continue; }
        let at = |p: usize| t[(t.len() * p / 100).min(t.len() - 1)];
        println!("{what}, {k}: median {:.3} ms, slowest 5% from {:.3}, longest {:.3}; {} of {}", at(50), at(95), at(100), t.len(), all.len());
    }
}
#[test]
#[ignore = "moves the pointer"]
fn cost() {
    unsafe {
        let h = CreateWindowExW(WS_EX_TOPMOST, w!("Static"), w!("moves"), WINDOW_STYLE(WS_POPUP.0 | WS_VISIBLE.0 | 0x100), 100, 100, 600, 400, None, None, None, None).unwrap();
        SetCursorPos(400, 300).unwrap();
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }
    static STOP: AtomicBool = AtomicBool::new(false);
    let cores = std::thread::available_parallelism().unwrap().get();
    for busy in [false, true] {
        STOP.store(false, SeqCst);
        let load: Vec<_> = (0..if busy { cores } else { 0 }).map(|_| std::thread::spawn(|| while !STOP.load(SeqCst) { std::hint::spin_loop(); })).collect();
        let (mut without, mut with, mut set) = (vec![], vec![], 0);
        for round in 0..20 {
            // Turn about, so that both have the same load.
            std::thread::sleep(super::quirks::OPENS + Duration::from_millis(100));
            assert!(!super::WATCHING.load(SeqCst), "still on");
            for n in 0..40 { without.push(one(n)); }
            set += i32::from(super::watch(0)); let _ = round;
            for n in 0..40 { with.push(one(n)); }
        }
        STOP.store(true, SeqCst);
        for l in load { l.join().unwrap(); }
        println!("{cores} cores, busy: {busy}, hook set {set} of 20");
        say("  without", &without);
        say("  with", &with);
    }
}
