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

/// Where a key goes that is sent to a page from behind.
#[test]
#[ignore = "opens windows and takes the front"]
fn where_a_key_goes() {
    let folder = stage::folder("probe");
    let form = stage::open(&folder, 0, "");
    let (u, someone) = (uia(), person::shown(form.front().unwrap()));
    unsafe { SetWindowPos(someone, None, 750, 500, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    pause(1000);
    let here = std::env::current_dir().unwrap().join("../../probe");
    let mut server = Command::new("python").args(["-m", "http.server", "8123", "--bind", "127.0.0.1", "--directory", here.to_str().unwrap()]).spawn().unwrap();
    let name = std::env::var("PART").unwrap();
    let program = if name == "Chrome" { r"C:\Program Files\Google\Chrome\Application\chrome.exe" } else { r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" };
    // What the person did last there, and which field the agent takes.
    for (case, page, label, first, bar, two) in [
        ("cursor in the address bar with letters, nothing chosen before", "keys.html", "Field", false, true, false),
        ("a field chosen, then the address bar with letters", "keys.html", "Field", true, true, false),
        ("a field in a frame of another website, then the address bar with letters", "keysframe.html", "Inner", true, true, false),
        ("a field in a frame of another website, no address bar", "keysframe.html", "Inner", true, false, false),
        ("two windows, a field chosen in each, the second last", "keys.html", "Field", true, false, true),
    ] {
        println!("\n=== {name}: {case}");
        let profile = folder.join(format!("{name}{}", case.len())).to_str().unwrap().to_owned();
        let open = |page: &str, x: i32| Command::new(program).args([&format!("--user-data-dir={profile}"), "--no-first-run", "--window-size=640,440", &format!("--window-position={x},20"), "--new-window", &format!("http://localhost:8123/{page}")]).spawn();
        let mut browser = open(page, 20).unwrap();
        let Some(window) = wait_for("Keys1") else { continue };
        pause(2000);
        let Some(field) = found(&u, window, label) else { continue };
        to_front(window);
        pause(400);
        if first { click_on(&field); pause(300) }
        let mut second = None;
        if two {
            open("keys.html?2", 60).unwrap();
            second = wait_for("Keys2");
            pause(2000);
            if let Some(w) = second { to_front(w); pause(300); if let Some(f) = found(&u, w, "Field") { click_on(&f) } pause(300) }
        }
        if bar {
            chord(VK_L);
            pause(300);
            for k in [VK_A, VK_B, VK_C] { person::tap(k); pause(60) }
            pause(500);
        }
        person::switch_to(someone);
        person::click_in(someone);
        pause(2500);
        let bar_says = |w: HWND| found(&u, w, "Address and search bar").and_then(|e| unsafe { e.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.ok()).map(|v| v.to_string()).unwrap_or_default();
        let field_says = |w: HWND, label: &str| found(&u, w, label).and_then(|e| unsafe { e.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.ok()).map(|v| v.to_string()).unwrap_or("gone".into());
        let report = |what: &str| {
            println!("  {what}: page {:?}, field {:?}, address bar {:?}", title(window), field_says(window, label), bar_says(window));
            if let Some(w) = second { println!("      second: page {:?}, field {:?}, address bar {:?}", title(w), field_says(w, "Field"), bar_says(w)) }
        };
        report("before");
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        let (engine, call) = stage::at_full();
        let app = pid.to_string();
        let steps = |steps: serde_json::Value| {
            let (eyes, theirs) = (std::sync::atomic::AtomicBool::new(true), someone.0 as isize);
            let (stayed, out) = std::thread::scope(|s| {
                let seen = s.spawn(|| { let mut stayed = true; while eyes.load(std::sync::atomic::Ordering::SeqCst) { stayed &= unsafe { GetForegroundWindow() }.0 as isize == theirs; pause(1) } stayed });
                let out = engine.act(&call, &app, &steps).text;
                eyes.store(false, std::sync::atomic::Ordering::SeqCst);
                (seen.join().unwrap(), out)
            });
            pause(700);
            format!("their app stayed in front {stayed}; {}", out.lines().take(3).collect::<Vec<_>>().join(" | "))
        };
        println!("  look: {}", engine.look(&call, Some(&app), None, None).text.lines().filter(|l| l.contains("window \"") || l.contains(label)).collect::<Vec<_>>().join(" / "));
        for (what, step) in [("the agent clicks the field", json!([{"do":"click","target":label}])), ("the agent presses x", json!([{"do":"press","target":"x"}])), ("the agent presses return", json!([{"do":"press","target":"return"}]))] {
            println!("  {what}: {}", steps(step));
            report("then");
        }
        for w in [second, Some(window)].into_iter().flatten() { let _ = unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) }; pause(400) }
        let _ = browser.kill();
        pause(500);
    }
    let _ = server.kill();
}
