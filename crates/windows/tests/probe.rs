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


/// Every change of what the two calls answer, by its time after the window came to the front.
fn series(window: HWND, come: impl FnOnce()) {
    let (w, t0) = (window.0 as isize, Instant::now());
    let ms = move || t0.elapsed().as_secs_f64() * 1000.0;
    let classic = std::thread::spawn(move || {
        let (window, mut last, mut all) = (HWND(w as _), String::new(), Vec::new());
        while t0.elapsed() < Duration::from_millis(900) {
            let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let ok = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(window, None), &mut i) }.is_ok();
            let front = unsafe { GetForegroundWindow() } == window;
            let which = |h: HWND| if h.is_invalid() { "null".into() } else if h == window { "the window itself".into() } else { format!("{} {:x}", class(h), h.0 as usize) };
            let now = format!("front {front}, ok {ok}, focus {}, caret {}", which(i.hwndFocus), which(i.hwndCaret));
            if now != last {
                all.push(format!("{:>6.1} ms {now}", ms()));
                last = now;
            }
            std::hint::spin_loop();
        }
        all
    });
    let element = std::thread::spawn(move || {
        let (window, u, mut last, mut all) = (HWND(w as _), uia(), String::new(), Vec::new());
        while t0.elapsed() < Duration::from_millis(900) {
            let from = ms();
            let now = match unsafe { u.GetFocusedElement() } { Ok(e) => one(&e, window), Err(e) => format!("error {:#x}", e.code().0) };
            if now != last {
                all.push(format!("asked {from:>6.1} told {:>6.1} ms {now}", ms()));
                last = now;
            }
        }
        all
    });
    pause(60);
    println!("      told to come at {:.1} ms", ms());
    come();
    for line in classic.join().unwrap() { println!("      window  {line}"); }
    for line in element.join().unwrap() { println!("      element {line}"); }
}
fn chord(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
    person::press(VK_CONTROL, false);
    person::press(key, false);
    person::press(key, true);
    person::press(VK_CONTROL, true);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn how_the_cursor_moves() {
    let folder = stage::folder("probe");
    let form = stage::open(&folder, 0, "two");
    let (u, someone) = (uia(), person::shown(form.front().unwrap()));
    unsafe { SetWindowPos(someone, None, 600, 400, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    pause(1000);
    let here = std::env::current_dir().unwrap().join("../../probe");
    let file = |name: &str| here.join(name).to_str().unwrap().to_owned();
    let mut server = Command::new("python").args(["-m", "http.server", "8123", "--bind", "127.0.0.1", "--directory", here.to_str().unwrap()]).spawn().unwrap();
    let note = folder.join("probe-note.txt");
    std::fs::write(&note, "words").unwrap();
    let ps = |f: &str| vec!["pwsh".to_owned(), "-STA".into(), "-File".into(), file(f)];
    let wait_for = |title: &str| {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(w) = named(title) { break Some(w) }
            if Instant::now() > end { println!("no window came: {title}"); break None }
            pause(50);
        }
    };
    let leave = || {
        person::switch_to(someone);
        let r = place(someone);
        person::click((r.left + 130, r.top + 12));
        pause(700);
    };
    let shut = |w: HWND| {
        let _ = unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        pause(700);
    };
    let ours = |window: HWND| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        let Some(app) = form.hands.apps().into_iter().find(|a| a.run == u64::from(pid)) else { return "the app isn't listed".to_owned() };
        match form.hands.read(&app, Scope::Visible, form.hands.now() + Duration::from_secs(3)) {
            Err(e) => format!("{e:?}"),
            Ok(v) => match v.focus {
                None => "None".into(),
                Some(id) => v.controls.iter().find(|c| c.id == id).map_or("an Id that no control has".into(), |c| format!("{:?} {:?}", c.role, c.label)),
            },
        }
    };
    let report = |state: &str, window: HWND| {
        let there = unsafe { GetForegroundWindow() } == window;
        println!("  -- {state} (in front: {there})\n      {}\n      ours: {}", says(&u, window), ours(window));
    };

    // 1. A field was chosen; the app comes back to the front.
    let apps: Vec<(&str, &str, Vec<String>, Option<(i32, i32)>)> = vec![
        ("Win32", "Contract", vec![], Some((160, 63))),
        ("Windows Forms", "Probe Forms", ps("forms.ps1"), Some((160, 63))),
        ("WPF", "Probe Wpf", ps("wpf.ps1"), Some((160, 63))),
        ("Notepad", "probe-note", vec!["notepad".into(), note.to_str().unwrap().into()], Some((200, 200))),
        ("Character Map", "Character Map", vec!["charmap".into()], None),
        ("Console", "Probe Console", vec!["conhost".into(), "cmd".into(), "/k".into(), "title Probe Console".into()], None),
    ];
    let part = std::env::var("PART").unwrap_or_default();
    for (app, title, start, at) in apps.into_iter().filter(|_| part == "apps") {
        println!("\n=== {app}");
        if let Some((program, args)) = start.split_first()
            && let Err(e) = Command::new(program).args(args).spawn()
        {
            println!("not here: {e}");
            continue;
        }
        let Some(window) = wait_for(title) else { continue };
        pause(2000);
        println!("class {}", class(window));
        let _ = unsafe { SetWindowPos(window, None, 20, 20, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        to_front(window);
        pause(400);
        if let Some((x, y)) = at {
            let r = place(window);
            person::click((r.left + x, r.top + y));
        } else if app == "Character Map"
            && let Ok(edit) = unsafe { FindWindowExW(Some(window), None, windows::core::w!("RICHEDIT50W"), None) }
                .or_else(|_| unsafe { FindWindowExW(Some(window), None, windows::core::w!("RichEdit20W"), None) })
        {
            let r = place(edit);
            person::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
        }
        pause(400);
        report("before", window);
        for round in 0..3 {
            leave();
            println!("  -- comes back, round {round}, as the front is lent");
            series(window, || person::switch_to(window));
            leave();
            println!("  -- comes back, round {round}, by a click on its title");
            series(window, || to_front(window));
        }
        report("at the end", window);
        leave();
        if app != "Win32" { shut(window) }
    }

    // 2. Pages. 3. The address bar, two windows, a frame of another website.
    let web = |name: &str| format!("http://localhost:8123/{name}");
    for (name, program) in [("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe"), ("Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")].into_iter().filter(|(name, _)| *name == part) {
        println!("\n=== {name}");
        let profile = folder.join(name).to_str().unwrap().to_owned();
        let open = |page: &str| Command::new(program).args([&format!("--user-data-dir={profile}"), "--no-first-run", "--window-size=700,500", "--window-position=20,20", "--new-window", &web(page)]).spawn();
        for (page, title) in [("plain.html", "Probe Plain"), ("body.html", "Probe Body"), ("design.html", "Probe Design"), ("frame.html", "Probe Frame"), ("page.html", "Probe Page")] {
            if let Err(e) = open(page) { println!("not here: {e}"); break }
            let Some(window) = wait_for(title) else { continue };
            pause(2500);
            to_front(window);
            pause(400);
            let find = |label: &str| unsafe {
                let is = u.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(label)).unwrap();
                u.ElementFromHandle(window).and_then(|t| t.FindFirst(TreeScope_Descendants, &is)).and_then(|e| e.CurrentBoundingRectangle()).ok()
            };
            let click_on = |label: &str| match find(label) {
                Some(r) => person::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2)),
                None => println!("  no {label:?} on it"),
            };
            match page {
                "frame.html" => click_on("Inner"),
                "page.html" => click_on("Field"),
                _ => { let r = place(window); person::click(((r.left + r.right) / 2, r.bottom - 80)) }
            }
            pause(600);
            report(&format!("{title}, chosen, in front"), window);
            leave();
            report(&format!("{title}, chosen, behind"), window);
            println!("  -- {title} comes back");
            series(window, || person::switch_to(window));
            if page == "page.html" {
                chord(windows::Win32::UI::Input::KeyboardAndMouse::VK_L);
                pause(500);
                report("cursor in the address bar after the field, in front", window);
                leave();
                report("cursor in the address bar after the field, behind", window);
                if open("second.html").is_ok() && let Some(second) = wait_for("Probe Second") {
                    pause(2500);
                    to_front(second);
                    pause(400);
                    let is = unsafe { u.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from("Second")) }.unwrap();
                    let r = unsafe { u.ElementFromHandle(second).and_then(|t| t.FindFirst(TreeScope_Descendants, &is)).and_then(|e| e.CurrentBoundingRectangle()) };
                    if let Ok(r) = r { person::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2)) } else { println!("  no second field") }
                    pause(500);
                    to_front(window);
                    pause(300);
                    click_on("Field");
                    pause(400);
                    report("two windows, a field chosen in each: the first, in front", window);
                    report("two windows: the second, behind it", second);
                    leave();
                    report("two windows, both behind: the first", window);
                    report("two windows, both behind: the second", second);
                    shut(second);
                }
            }
            leave();
            shut(window);
        }
    }
    let _ = server.kill();
}
