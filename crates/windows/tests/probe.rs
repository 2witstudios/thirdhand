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
        format!("{whose}type {} class {:?}{itself}", e.CurrentControlType().map_or(0, |t| t.0), e.CurrentClassName().unwrap_or_default().to_string())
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

#[test]
#[ignore = "opens windows and takes the front"]
fn where_the_cursor_is() {
    let folder = stage::folder("probe");
    let form = stage::open(&folder, 0, "");
    let (u, someone) = (uia(), person::shown(form.front().unwrap()));
    unsafe { SetWindowPos(someone, None, 600, 400, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    pause(1000);
    let here = std::env::current_dir().unwrap().join("../../probe");
    let file = |name: &str| here.join(name).to_str().unwrap().to_owned();
    let note = folder.join("probe-note.txt");
    std::fs::write(&note, "words").unwrap();
    let profile = folder.join("chrome").to_str().unwrap().to_owned();
    let chrome = r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_owned();
    let page = format!("file:///{}", file("page.html").replace('\\', "/"));
    let apps: Vec<(&str, &str, Vec<String>)> = vec![
        ("Calculator", "Calculator", vec!["cmd".into(), "/c".into(), "start calculator:".into()]),
    ];
    for (app, title, start) in apps {
        println!("\n=== {app}");
        if let Some((program, args)) = start.split_first() {
            if let Err(e) = Command::new(program).args(args).spawn() {
                println!("not here: {e}");
                continue;
            }
        }
        let end = Instant::now() + Duration::from_secs(20);
        let window = loop {
            if let Some(w) = named(title) { break Some(w) }
            if Instant::now() > end { break None }
            pause(50);
        };
        let Some(window) = window else { println!("no window came"); continue };
        pause(2500);
        println!("class {}", class(window));
        let _ = unsafe { SetWindowPos(window, None, 20, 20, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        let name = {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
            form.hands.apps().into_iter().find(|a| a.run == u64::from(pid) || title == "Calculator" && a.name.contains("Calc"))
        };
        let ours = |what: &str| {
            let Some(app) = &name else { return "the app isn't listed".to_owned() };
            match form.hands.read(app, Scope::Visible, form.hands.now() + Duration::from_secs(3)) {
                Err(e) => format!("{what}: {e:?}"),
                Ok(v) => match v.focus {
                    None => "focus: None".into(),
                    Some(id) => v.controls.iter().find(|c| c.id == id).map_or("focus: an Id that no control has".into(), |c| format!("focus: {:?} {:?}", c.role, c.label)),
                },
            }
        };
        let report = |state: &str| {
            let there = unsafe { GetForegroundWindow() } == window;
            if let Some(app) = &name {
                println!("  run {} {:?}, window's process {:?}", app.run, app.name, person::run_of(window));
                let mut last = None;
                while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
                    last = Some(next);
                    let kids = { let mut k = Vec::new(); let mut l = None; while let Ok(c) = unsafe { FindWindowExW(Some(next), l, None, None) } { k.push(format!("{} of {:?}", class(c), person::run_of(c))); l = Some(c); } k };
                    let of = person::run_of(next);
                    if of != Some(app.run) && of != person::run_of(window) { continue }
                    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                    let ok = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(next, None), &mut i) };
                    println!("    {next:?} {} of {of:?} visible {} focus {ok:?} {:?} {} inside {kids:?}", class(next), unsafe { IsWindowVisible(next) }.as_bool(), i.hwndFocus, class(i.hwndFocus));
                }
            }
            println!("  -- {state} (in front: {there})\n      {}\n      ours: {}", says(&u, window), ours("read"));
        };
        let leave = || {
            person::switch_to(someone);
            let r = place(someone);
            person::click((r.left + 130, r.top + 12));
            pause(700);
        };
        for state in ["nothing chosen", "in a field"] {
            if state == "in a field" {
                to_front(window);
                pause(300);
                let find = |kind: UIA_CONTROLTYPE_ID| unsafe {
                    let is = u.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0)).unwrap();
                    let all = u.ElementFromHandle(window).and_then(|t| t.FindAll(TreeScope_Descendants, &is)).ok()?;
                    (0..all.Length().ok()?).filter_map(|n| all.GetElement(n).ok()).filter(|e| !e.CurrentName().unwrap_or_default().to_string().contains("ddress")).next()
                };
                let Some(field) = find(UIA_EditControlTypeId).or_else(|| find(UIA_DocumentControlTypeId)) else {
                    println!("  no field");
                    continue;
                };
                let r = unsafe { field.CurrentBoundingRectangle() }.unwrap();
                person::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
                pause(300);
            } else if app == "Chrome" {
                // The new window has the cursor in its address: a click in the empty page takes it away.
                to_front(window);
                pause(300);
                let r = place(window);
                person::click(((r.left + r.right) / 2, r.bottom - 60));
                pause(300);
                report("in front");
            }
            leave();
            report(&format!("{state}, behind"));
            to_front(window);
            let (from, mut last) = (Instant::now(), String::new());
            // How soon it is said, with the call that waits for nobody.
            while from.elapsed() < Duration::from_millis(400) {
                let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                let ok = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(window, None), &mut i) }.is_ok();
                let front = unsafe { GetForegroundWindow() } == window;
                let now = format!("front {front}, ok {ok}, focus {}", if i.hwndFocus.is_invalid() { "null".into() } else if i.hwndFocus == window { "the window itself".into() } else { class(i.hwndFocus) });
                if now != last {
                    println!("      {:>6.1} ms after the click on its title: {now}", from.elapsed().as_secs_f64() * 1000.0);
                    last = now;
                }
                std::hint::spin_loop();
            }
            report(&format!("{state}, in front"));
        }
        leave();
        if app != "Win32" {
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            pause(500);
        }
    }
}
