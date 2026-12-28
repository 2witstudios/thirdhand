//! What Windows says about where an app's cursor is.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::undocumented_unsafe_blocks, clippy::print_stdout)]
use std::process::Command;
use std::time::{Duration, Instant};

use hands::contract::Stage as _;
use hands::{Hands, Scope};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

mod person;
mod stage;

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}
fn named(window: &str) -> Option<HWND> {
    let mut last = None;
    while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
        let mut b = [0u16; 200];
        let n = unsafe { GetWindowTextW(next, &mut b) };
        if unsafe { IsWindowVisible(next) }.as_bool() && String::from_utf16_lossy(&b[..n as usize]).contains(window) {
            return Some(next);
        }
        last = Some(next);
    }
    None
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 100];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}
fn uia() -> IUIAutomation {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap()
    }
}
fn one(e: &IUIAutomationElement, window: HWND) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let whose = if e.CurrentProcessId().unwrap_or(0) as u32 == pid { "" } else { "OF ANOTHER PROCESS " };
        let native = e.CurrentNativeWindowHandle().unwrap_or_default();
        let itself = if native == window { " (the window itself)" } else { "" };
        let has = |p: UIA_PROPERTY_ID| e.GetCurrentPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok());
        format!("{whose}type {} class {:?} name {:?} framework {:?} password {:?} value {:?} text {:?} read only {:?}{itself}", e.CurrentControlType().map_or(0, |t| t.0), e.CurrentClassName().unwrap_or_default().to_string(), e.CurrentName().unwrap_or_default().to_string(), e.CurrentFrameworkId().unwrap_or_default().to_string(), e.CurrentIsPassword().map(|b| b.as_bool()), has(UIA_IsValuePatternAvailablePropertyId), has(UIA_IsTextPatternAvailablePropertyId), has(UIA_ValueIsReadOnlyPropertyId))
    }
}
/// What each call answers.
fn says(u: &IUIAutomation, window: HWND) -> String {
    unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let which = |h: HWND| if h.is_invalid() { "null".into() } else if h == window { "the window itself".into() } else { format!("a {}", class(h)) };
        let gui = match GetGUIThreadInfo(thread, &mut i) {
            Ok(()) => format!("ok, hwndFocus {}, hwndActive {}, hwndCaret {}", which(i.hwndFocus), which(i.hwndActive), which(i.hwndCaret)),
            Err(e) => format!("error {e}"),
        };
        let me = GetCurrentThreadId();
        let joined = AttachThreadInput(me, thread, true).as_bool();
        let get = GetFocus();
        let _ = AttachThreadInput(me, thread, false);
        let focused = match u.GetFocusedElement() { Ok(e) => one(&e, window), Err(e) => format!("error {:#x}", e.code().0) };
        let yes = u.CreatePropertyCondition(UIA_HasKeyboardFocusPropertyId, &VARIANT::from(true)).unwrap();
        let tree = match u.ElementFromHandle(window) {
            Err(e) => format!("no window: {:#x}", e.code().0),
            Ok(top) => match top.FindAll(TreeScope_Subtree, &yes) {
                Err(e) => format!("error or none {:#x}", e.code().0),
                Ok(all) => {
                    let n = all.Length().unwrap_or(-1);
                    let each: Vec<String> = (0..n).filter_map(|k| all.GetElement(k).ok()).map(|e| one(&e, window)).collect();
                    format!("{n} {each:?}")
                }
            },
        };
        let all = u.CreateTrueCondition().and_then(|c| u.ElementFromHandle(window)?.FindAll(TreeScope_Subtree, &c)).and_then(|a| a.Length()).unwrap_or(-1);
        let gui = format!("{gui}, flags {:#x}; {all} elements in its tree", i.flags.0);
        format!("GetGUIThreadInfo: {gui}\n      GetFocus (joined {joined}): {}\n      GetFocusedElement: {focused}\n      HasKeyboardFocus in its tree: {tree}", which(get))
    }
}
fn place(window: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetWindowRect(window, &mut r) }.unwrap();
    r
}
/// By its title, which changes nothing about where the cursor is.
fn to_front(window: HWND) {
    let r = place(window);
    if unsafe { GetForegroundWindow() } != window {
        person::click((r.left + 130, r.top + 12));
    }
}


fn chord(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
    person::press(VK_CONTROL, false);
    person::press(key, false);
    person::press(key, true);
    person::press(VK_CONTROL, true);
}


use hands::contract::Stage as _;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn wait_for(title: &str) -> Option<HWND> {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if let Some(w) = named(title) { return Some(w) }
        pause(50);
    }
    println!("no window came: {title}");
    None
}
fn found(u: &IUIAutomation, window: HWND, label: &str) -> Option<IUIAutomationElement> {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        let e = unsafe {
            let is = u.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(label)).unwrap();
            u.ElementFromHandle(window).and_then(|t| t.FindFirst(TreeScope_Descendants, &is))
        };
        if let Ok(e) = e { return Some(e) }
        pause(100);
    }
    println!("no {label:?} on it");
    None
}
fn click_on(e: &IUIAutomationElement) {
    let r = unsafe { e.CurrentBoundingRectangle() }.unwrap();
    person::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
}
fn title(w: HWND) -> String {
    let mut b = [0u16; 300];
    let n = unsafe { GetWindowTextW(w, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}


/// What has the focus while the browser is in front, each time it changes, in ms since `start`.
fn eyes(browser: HWND, start: Instant, on: &std::sync::atomic::AtomicBool) -> Vec<String> {
    let u = uia();
    let pid = |h: HWND| { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)) }; p };
    let (mine, mut last, mut all) = (pid(browser), String::new(), Vec::new());
    while on.load(std::sync::atomic::Ordering::SeqCst) {
        let front = unsafe { GetForegroundWindow() };
        let now = if pid(front) != mine { "another app".to_owned() } else {
            let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let gui = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(front, None), &mut i) }.map_or("?".into(), |()| if i.hwndFocus.is_invalid() { "null".into() } else { class(i.hwndFocus) });
            let e = unsafe { u.GetFocusedElement() }.map_or_else(|e| format!("{:#x}", e.code().0), |e| unsafe { format!("{} {:?}", e.CurrentControlType().map_or(0, |t| t.0), e.CurrentName().unwrap_or_default().to_string()) });
            format!("{} focus {gui}, element {e}", if front == browser { "the window" } else { "another window of it" })
        };
        if now != last { all.push(format!("{} ms {now}", start.elapsed().as_millis())); last = now; }
        pause(1);
    }
    all
}


/// Whether a key reaches a page, by how long the browser had the front before and has it after.
#[test]
#[ignore = "opens windows and takes the front"]
fn which_keys_arrive() {
    let folder = stage::folder("probe");
    let form = stage::open(&folder, 0, "");
    let (u, someone) = (uia(), person::shown(form.front().unwrap()));
    unsafe { SetWindowPos(someone, None, 300, 470, 400, 200, SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    pause(800);
    let here = std::env::current_dir().unwrap().join("../../probe");
    let mut server = Command::new("python").args(["-m", "http.server", "8123", "--bind", "127.0.0.1", "--directory", here.to_str().unwrap()]).stderr(std::process::Stdio::null()).spawn().unwrap();
    let (name, case) = (std::env::var("PART").unwrap(), std::env::var("PACE").unwrap());
    let program = if name == "Chrome" { r"C:\Program Files\Google\Chrome\Application\chrome.exe" } else { r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" };
    let profile = folder.join(&name).to_str().unwrap().to_owned();
    let mut browser = Command::new(program).args([&format!("--user-data-dir={profile}"), "--no-first-run", "--window-size=640,440", "--window-position=20,20", "--new-window", "http://localhost:8123/keys.html"]).stderr(std::process::Stdio::null()).spawn().unwrap();
    let window = wait_for("Keys1").unwrap();
    pause(1500);
    let field = found(&u, window, "Field").unwrap();
    if case != "unused" { to_front(window); pause(300); click_on(&field); pause(300) }
    if case == "address" {
        chord(VK_L);
        pause(300);
        for k in [VK_A, VK_B, VK_C] { person::tap(k); pause(60) }
        pause(300);
    }
    let away = || { person::switch_to(someone); pause(100); (unsafe { GetForegroundWindow() }) == someone };
    println!("=== {name}, {case}: theirs in front {}", away());
    pause(2300);
    let says = |label: &str| found(&u, window, label).and_then(|e| unsafe { e.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.ok()).map(|v| v.to_string()).unwrap_or("gone".into());
    // The engine isn't used here: it would send the browser back by itself. What the browser itself tells of the key: the
    // value of what has the cursor, asked again and again.
    let ask = || { let mut a = 0; unsafe { SendMessageTimeoutW(window, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut a)) }; };
    let value = |e: &IUIAutomationElement| unsafe { e.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.map(|v| v.to_string()).unwrap_or_default();
    let busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
        let busy = std::sync::Arc::clone(&busy);
        std::thread::spawn(move || loop { if busy.load(std::sync::atomic::Ordering::SeqCst) { std::hint::spin_loop() } else { std::thread::park_timeout(Duration::from_millis(5)) } });
    }
    let ways: [(&str, u64); 9] = [("pause", 1), ("pause", 2), ("pause", 3), ("pause", 5), ("pause", 7), ("pause", 10), ("pause", 15), ("pause", 20), ("until it shows", 200)];
    for load in [false, true] {
        busy.store(load, std::sync::atomic::Ordering::SeqCst);
        let mut all = vec![(0usize, 0usize, Vec::<f64>::new()); ways.len()];
        for _ in 0..12 {
            for (n, (way, ms)) in ways.iter().enumerate() {
                let count = || says("Field").matches('x').count() + says("Address and search bar").matches('x').count();
                let was = count();
                let start = Instant::now();
                person::switch_to(window);
                while unsafe { GetForegroundWindow() } != window && start.elapsed() < Duration::from_millis(500) { std::hint::spin_loop() }
                if unsafe { GetForegroundWindow() } != window { continue }
                ask();
                let there = unsafe { u.GetFocusedElement() }.ok();
                let before = there.as_ref().map(&value);
                person::tap(VK_X);
                let sent = Instant::now();
                let end = Duration::from_millis(*ms);
                if *way == "pause" {
                    // To the point, which no sleep is.
                    while sent.elapsed() < end { std::thread::yield_now() }
                } else {
                    while sent.elapsed() < end {
                        if there.as_ref().map(&value) != before { all[n].1 += 1; break }
                        std::thread::yield_now();
                    }
                }
                all[n].2.push(sent.elapsed().as_secs_f64() * 1000.0);
                person::switch_to(someone);
                pause(130);
                all[n].0 += count().saturating_sub(was);
            }
        }
        for ((way, ms), (heard, shown, mut took)) in ways.iter().zip(all) {
            took.sort_by(f64::total_cmp);
            if took.is_empty() { continue }
            println!("  busy {load}, {way} {ms}: {heard} of {} arrived; shown {shown}; it took {:.2} ms, at most {:.2}", took.len(), took[took.len() / 2], took[took.len() - 1]);
        }
    }
    let _ = browser.kill();
    let _ = server.kill();
}
