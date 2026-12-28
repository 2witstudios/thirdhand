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

/// Where a key goes that is sent to a page in front.
#[test]
#[ignore = "opens windows and takes the front"]
fn where_a_key_goes() {
    let folder = stage::folder("probe");
    let form = stage::open(&folder, 0, "");
    let (u, someone) = (uia(), person::shown(form.front().unwrap()));
    unsafe { SetWindowPos(someone, None, 750, 500, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    pause(800);
    let here = std::env::current_dir().unwrap().join("../../probe");
    let mut server = Command::new("python").args(["-m", "http.server", "8123", "--bind", "127.0.0.1", "--directory", here.to_str().unwrap()]).stderr(std::process::Stdio::null()).spawn().unwrap();
    let (name, slow) = (std::env::var("PART").unwrap(), std::env::var("PACE").unwrap() == "slow");
    let program = if name == "Chrome" { r"C:\Program Files\Google\Chrome\Application\chrome.exe" } else { r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" };
    let click = json!({"do":"click","target":"Field"});
    let same = json!({"do":"type","target":"Field","text":"words"});
    // Whether the person ever used the window, whether they chose the field, and whether the address bar was last.
    for (case, used, first, bar, two, step) in [
        ("they never used that window; the agent clicks the field", false, false, false, false, &click),
        ("they never used that window; the agent types what is there already", false, false, false, false, &same),
        ("they clicked its title; the agent clicks the field", true, false, false, false, &click),
        ("they chose the field; the agent clicks it", true, true, false, false, &click),
        ("letters in the address bar; the agent clicks the field", true, false, true, false, &click),
        ("the field, then letters in the address bar; the agent clicks the field", true, true, true, false, &click),
        ("two windows, a field chosen in each, the second last; the agent clicks the first's", true, true, false, true, &click),
    ] {
        println!("\n=== {name}: {case}");
        let profile = folder.join(format!("{name}{}", case.len())).to_str().unwrap().to_owned();
        let open = |page: &str, x: i32| Command::new(program).args([&format!("--user-data-dir={profile}"), "--no-first-run", "--window-size=640,440", &format!("--window-position={x},20"), "--new-window", &format!("http://localhost:8123/{page}")]).stderr(std::process::Stdio::null()).spawn();
        let mut browser = open("keys.html", 20).unwrap();
        let Some(window) = wait_for("Keys1") else { continue };
        pause(1500);
        let Some(field) = found(&u, window, "Field") else { continue };
        if used { to_front(window); pause(300) }
        if first { click_on(&field); pause(300) }
        let mut second = None;
        if two {
            open("keys.html?2", 60).unwrap();
            second = wait_for("Keys2");
            pause(1500);
            if let Some(w) = second { to_front(w); pause(300); if let Some(f) = found(&u, w, "Second") { click_on(&f) } pause(300) }
        }
        if bar {
            chord(VK_L);
            pause(300);
            for k in [VK_A, VK_B, VK_C] { person::tap(k); pause(60) }
            pause(300);
        }
        person::switch_to(someone);
        person::click_in(someone);
        pause(2300);
        let says = |w: HWND, label: &str| found(&u, w, label).and_then(|e| unsafe { e.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.ok()).map(|v| v.to_string()).unwrap_or("gone".into());
        let report = |what: &str| {
            println!("  {what}: page {:?}, field {:?}, address bar {:?}", title(window), says(window, "Field"), says(window, "Address and search bar"));
            if let Some(w) = second { println!("      second: page {:?}, field {:?}, address bar {:?}", title(w), says(w, "Second"), says(w, "Address and search bar")) }
        };
        println!("  in front: {:?}", title(unsafe { GetForegroundWindow() }));
        report("before");
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        let (engine, call) = stage::at_full();
        let app = pid.to_string();
        engine.look(&call, Some(&app), None, None);
        // Edge calls it otherwise, and a second key goes to a field that the first one was in.
        for key in ["x", "y"] {
            let press = json!({"do":"press","target":key});
            let steps = match (key, slow) {
                ("x", false) => json!([step, press]),
                ("x", true) => json!([step, {"do":"front"}, {"do":"wait","target":"never there","seconds":1}, press]),
                (_, false) => json!([press]),
                _ => json!([{"do":"front"}, {"do":"wait","target":"never there","seconds":1}, press]),
            };
            let (on, start, at) = (std::sync::atomic::AtomicBool::new(true), Instant::now(), window.0 as isize);
            let (seen, out) = std::thread::scope(|s| {
                let seen = s.spawn(|| eyes(HWND(at as *mut _), start, &on));
                let out = engine.act(&call, &app, &steps).text;
                on.store(false, std::sync::atomic::Ordering::SeqCst);
                (seen.join().unwrap(), out)
            });
            for l in seen { println!("      {l}") }
            println!("  {key}, after {} ms: {}", start.elapsed().as_millis(), out.lines().take(if slow { 5 } else { 3 }).collect::<Vec<_>>().join(" | "));
            pause(500);
            report("then");
            if slow { person::switch_to(someone); person::click_in(someone); pause(2300) }
        }
        for w in [second, Some(window)].into_iter().flatten() { let _ = unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) }; pause(300) }
        let _ = browser.kill();
        pause(300);
    }
    let _ = server.kill();
}
