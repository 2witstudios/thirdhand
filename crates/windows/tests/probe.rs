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


/// All that the focused element says of itself, and which windows it lies in.
fn whole(u: &IUIAutomation, frame: HWND) -> String {
    unsafe {
        let Ok(e) = u.GetFocusedElement() else { return "none".into() };
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let _ = GetGUIThreadInfo(GetWindowThreadProcessId(frame, None), &mut i);
        let mut its = 0;
        GetWindowThreadProcessId(i.hwndFocus, Some(&mut its));
        let is = |p: UIA_PROPERTY_ID| e.GetCurrentPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok());
        let core = format!("hwndFocus {} of {its}, its root is the frame {}, its parent {}, element of {}", class(i.hwndFocus), GetAncestor(i.hwndFocus, GA_ROOT) == frame, GetParent(i.hwndFocus).map_or("none".into(), |p| if p == frame { "the frame".into() } else { class(p) }), e.CurrentProcessId().unwrap_or(0));
        format!("{core}\n      {}\n      automation id {:?}, focusable {:?}, enabled {:?}, content {:?}, LegacyState {:?}, legacy role {:?}", one(&e, frame), e.CurrentAutomationId().unwrap_or_default().to_string(), e.CurrentIsKeyboardFocusable().map(|b| b.as_bool()), is(UIA_IsEnabledPropertyId), is(UIA_IsContentElementPropertyId), e.GetCurrentPropertyValue(UIA_LegacyIAccessibleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()), e.GetCurrentPropertyValue(UIA_LegacyIAccessibleRolePropertyId).ok().and_then(|v| i32::try_from(&v).ok()))
    }
}

#[test]
#[ignore = "opens windows and takes the front"]
fn calculator() {
    let folder = stage::folder("probe");
    let form = stage::open(&folder, 0, "two");
    let (u, someone) = (uia(), person::shown(form.front().unwrap()));
    unsafe { SetWindowPos(someone, None, 700, 500, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.unwrap();
    Command::new("cmd").args(["/c", "start calc"]).spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(25);
    let frame = loop {
        if let Some(w) = named("Calculator") { break w }
        assert!(Instant::now() < end, "no Calculator came");
        pause(50);
    };
    pause(3000);
    println!("class {}", class(frame));
    println!("apps: {:?}", form.hands.apps().iter().map(|a| (a.name.clone(), a.run, a.running)).collect::<Vec<_>>());
    let app = form.hands.apps().into_iter().find(|a| a.name.contains("Calc")).or_else(|| form.hands.find("Calculator")).unwrap();
    let show = |what: &str, all: bool| {
        println!("\n  -- {what} (in front: {})\n      {}", unsafe { GetForegroundWindow() } == frame, whole(&u, frame));
        match form.hands.read(&app, Scope::Visible, form.hands.now() + Duration::from_secs(3)) {
            Err(e) => println!("      ours {e:?}"),
            Ok(v) => {
                println!("      ours: focus {:?} {:?}", v.focus, v.focus.and_then(|id| v.get(id)).map(|c| (c.role, c.label.clone(), c.value.clone())));
                if all { for c in &v.controls { println!("        {:?} {:?} {:?} {:?}", c.id, c.role, c.label, c.value) } }
            }
        }
    };
    let leave = || { person::switch_to(someone); pause(700) };
    let find = |label: &str| unsafe {
        let is = u.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(label)).unwrap();
        u.ElementFromHandle(frame).and_then(|t| t.FindFirst(TreeScope_Descendants, &is))
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_TAB};
    to_front(frame); pause(500); show("as it opened, in front", true);
    leave(); show("behind", false);
    person::switch_to(frame); pause(500); show("as the front is lent", false);
    person::tap(VIRTUAL_KEY(b'7' as u16)); pause(400); show("after the person typed 7", false);
    leave();
    for label in ["One", "1"] {
        if let Ok(e) = find(label) {
            println!("\n  pressing {label:?} from behind through UI Automation");
            let pressed = unsafe { e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|i| i.Invoke()) };
            println!("  {pressed:?}");
            pause(400); show("behind, after that press", false);
            person::switch_to(frame); pause(500); show("lent again after that press", false);
            let r = unsafe { e.CurrentBoundingRectangle() }.unwrap();
            person::click(((r.left + r.right) / 2, (r.top + r.bottom) / 2)); pause(400); show("after the person's click on it", false);
            person::tap(VIRTUAL_KEY(b'7' as u16)); pause(400); show("and after they typed 7", false);
            break;
        }
    }
    person::tap(VK_TAB); pause(300); show("after Tab", false);
    println!("  -- comes back"); leave();
    series(frame, || person::switch_to(frame));
    let _ = unsafe { PostMessageW(Some(frame), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}
