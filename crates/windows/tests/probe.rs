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
        format!("{whose}type {} class {:?} name {:?} framework {:?} password {:?} value {:?} text {:?}{itself}", e.CurrentControlType().map_or(0, |t| t.0), e.CurrentClassName().unwrap_or_default().to_string(), e.CurrentName().unwrap_or_default().to_string(), e.CurrentFrameworkId().unwrap_or_default().to_string(), e.CurrentIsPassword().map(|b| b.as_bool()), has(UIA_IsValuePatternAvailablePropertyId), has(UIA_IsTextPatternAvailablePropertyId))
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
    let edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".to_owned();
    let _ = (&note, &chrome);
    let ps = |f: &str| vec!["pwsh".into(), "-STA".into(), "-File".into(), file(f)];
    let mintty = r"C:\Program Files\Git\usr\bin\mintty.exe".to_owned();
    // Whether it has two fields at the same places, the second a password.
    let apps: Vec<(&str, &str, Vec<String>, bool)> = vec![
        ("Windows Forms", "Probe Forms", ps("forms.ps1"), true),
        ("WPF", "Probe Wpf", ps("wpf.ps1"), true),
        ("Tk", "Probe Tk", vec!["python".into(), file("tk.py")], true),
        ("Java Swing", "Probe Swing", vec!["java".into(), file("Swing.java")], true),
        ("mintty, asking for a password", "Probe Mintty", vec![mintty, "-t".into(), "Probe Mintty".into(), "/usr/bin/bash".into(), "-c".into(), "read -s -p Password: x; sleep 60".into()], false),
        ("Explorer", "probe-folder", vec!["explorer".into(), { let f = folder.join("probe-folder"); std::fs::create_dir_all(f.join("inside")).unwrap(); f.to_str().unwrap().into() }], false),
        ("Edge", "Probe Page", vec![edge, format!("--user-data-dir={profile}"), "--no-first-run".into(), "--new-window".into(), page], false),
    ];
    for (app, title, start, fields) in apps {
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
            println!("  -- {state} (in front: {there})\n      {}\n      ours: {}", says(&u, window), ours("read"));
        };
        let leave = || {
            person::switch_to(someone);
            let r = place(someone);
            person::click((r.left + 130, r.top + 12));
            pause(700);
        };
        if app == "Edge" {
            to_front(window);
            pause(500);
            report("as it opened, in front");
            let r = place(window);
            person::click(((r.left + r.right) / 2, r.bottom - 60));
            pause(500);
        }
        let states: &[(&str, Option<i32>)] = if fields { &[("nothing chosen", None), ("in a text", Some(63)), ("in a password", Some(103))] } else { &[("nothing chosen", None)] };
        for (state, at) in states {
            to_front(window);
            pause(300);
            if let Some(y) = at {
                let r = place(window);
                person::click((r.left + 160, r.top + y));
                pause(300);
            }
            report(&format!("{state}, in front"));
            leave();
            report(&format!("{state}, behind"));
            to_front(window);
            pause(500);
            report(&format!("{state}, in front again"));
        }
        leave();
        if app != "Win32" {
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            pause(500);
        }
    }
}
