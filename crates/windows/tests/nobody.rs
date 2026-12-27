//! Measuring: whether a step brings its app forward when nobody has touched anything for a while.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)]
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

use engine::{Call, Engine, Limits};
use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_hands::Windows;

mod person;
mod stage;
use person::{in_front, last_input, press, shown};
use stage::{Nobody, open};

const MARK: isize = WS_EX_NOACTIVATE.0 as isize;

#[test]
#[ignore = "started by the other"]
fn a_key() { if std::env::var_os("KEY").is_some() { press(VK_SHIFT, false); press(VK_SHIFT, true); } }

#[test]
#[ignore = "opens windows and takes the front"]
fn measure() {
    let folder = std::env::temp_dir().join(format!("thirdhand-nobody-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut lock = 0u32;
    unsafe { SystemParametersInfoW(SPI_GETFOREGROUNDLOCKTIMEOUT, 0, Some((&raw mut lock).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.unwrap();
    println!("RESULT the lock is {lock} ms");
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    let pass = |ms| { let e = Instant::now() + Duration::from_millis(ms); while Instant::now() < e { std::thread::yield_now() } };
    let mut n = 0;
    for time in [lock, 0, 200_000] {
        unsafe { SystemParametersInfoW(SPI_SETFOREGROUNDLOCKTIMEOUT, 0, Some(time as usize as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.unwrap_or_else(|e| println!("RESULT set {time}: {e}"));
        for key in [false, true] { for mark in [false, true] { for over in [false, true] {
            n += 1;
            let form = open(&folder, n, "form");
            let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
            let (tw, ow) = (shown(theirs), shown(other));
            let mut all = Vec::new();
            for target in ["News", "Before", "Go", "News", "News"] {
                if over { unsafe { SetWindowPos(ow, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }.unwrap(); pass(100); }
                if key { let _ = std::process::Command::new(std::env::current_exe().unwrap()).args(["--ignored", "--exact", "a_key"]).env("KEY", "1").output(); }
                let ex = |on: bool| unsafe { let s = GetWindowLongPtrW(ow, GWL_EXSTYLE); SetWindowLongPtrW(ow, GWL_EXSTYLE, if on { s | MARK } else { s & !MARK }); };
                if mark { ex(true) }
                let idle = unsafe { GetTickCount() }.wrapping_sub(last_input());
                let on = AtomicBool::new(true);
                let (times, longest) = std::thread::scope(|s| {
                    let look = s.spawn(|| { let (mut t, mut long, mut since) = (0, 0u128, None::<Instant>);
                        while on.load(SeqCst) { if in_front() == Some(other) { let f = *since.get_or_insert_with(|| { t += 1; Instant::now() }); long = long.max(f.elapsed().as_micros()) } else { since = None } std::thread::yield_now(); } (t, long) });
                    engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": target }]));
                    pass(500); on.store(false, SeqCst); look.join().unwrap() });
                if mark { ex(false) }
                let is_over = std::iter::successors(Some(tw), |h| unsafe { GetWindow(*h, GW_HWNDPREV) }.ok()).any(|h| h == ow);
                all.push(format!("{target} {times}x{:.1}ms{}{}", longest as f64 / 1000.0, if is_over { " over" } else { "" }, if form.front() == Some(theirs) { "" } else { " LEFT" }) + &format!(" idle {idle}"));
            }
            println!("RESULT lock {time}, key {key}, mark {mark}, over {over}: {}", all.join("; "));
        } } }
    }
}
