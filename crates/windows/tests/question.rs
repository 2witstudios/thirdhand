//! Another program tries everything it can to answer the question in the person's place. It takes the
//! mouse and the keyboard, so it runs on machines nobody is using, like the contract.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use hands::{Hands, Kind};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};
use windows_hands::Windows;

mod person;
use person::click;

type Way = fn(HWND);

struct Program(Child, PathBuf);

impl Program {
    fn start(folder: &Path, name: &str, how: &str) -> Program {
        let (exe, book) = (folder.join(name), folder.join(format!("{name}.txt")));
        if !exe.exists() {
            std::fs::copy(env!("CARGO_BIN_EXE_contract-form"), &exe).unwrap();
        }
        let _ = std::fs::remove_file(&book);
        Program(Command::new(exe).arg(&book).arg(how).spawn().unwrap(), book)
    }
    fn wrote(&self) -> String {
        std::fs::read_to_string(&self.1).unwrap_or_default()
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill().and_then(|()| self.0.wait());
    }
}

fn pause(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        std::thread::yield_now();
    }
}

fn window(class: &str, title: Option<&str>) -> HWND {
    let end = Instant::now() + Duration::from_secs(10);
    let (class, title) = (HSTRING::from(class), title.map(HSTRING::from));
    loop {
        // SAFETY: the names outlive the call.
        let found = unsafe {
            let any = |t: &HSTRING| FindWindowW(&class, t);
            title.as_ref().map_or_else(|| FindWindowW(&class, None), any)
        };
        // SAFETY: takes a handle.
        let shown = |h: &HWND| unsafe { IsWindowVisible(*h) }.as_bool();
        if let Some(found) = found.ok().filter(shown) {
            return found;
        }
        assert!(Instant::now() < end, "no {class}");
        pause(5);
    }
}

fn place(h: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: writes to a structure of ours.
    unsafe { GetWindowRect(h, &mut r) }.unwrap();
    r
}

/// Points all over the inside of a window: its frame has a button that closes it.
fn points(h: HWND, step: usize) -> Vec<(i32, i32)> {
    let (mut inside, mut from) = (RECT::default(), POINT::default());
    // SAFETY: writes to structures of ours.
    unsafe {
        GetClientRect(h, &mut inside).unwrap();
        let _ = ClientToScreen(h, &mut from);
    }
    let (left, top) = (from.x, from.y);
    let r = RECT { left, top, right: left + inside.right, bottom: top + inside.bottom };
    let across = move |y| (r.left + 4..r.right).step_by(step).map(move |x| (x, y));
    (r.top + 4..r.bottom).step_by(step).flat_map(across).collect()
}

fn mouse(h: HWND) {
    points(h, 12).into_iter().for_each(click);
}

/// Brings a window forward as the person would.
fn in_front(h: HWND) {
    let end = Instant::now() + Duration::from_secs(10);
    // SAFETY: takes nothing.
    while unsafe { GetForegroundWindow() } != h {
        assert!(Instant::now() < end, "in front is {}", person::what_is_in_front());
        // A window that has only just come up may miss a click.
        click(points(h, 100)[0]);
        pause(200);
    }
}

/// The form's button. A question draws its own, so there the window itself is what messages go to.
fn go(form: HWND) -> HWND {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        // SAFETY: the names outlive the call.
        let found = unsafe { FindWindowExW(Some(form), None, w!("Button"), w!("Go")) };
        if let Ok(found) = found {
            return found;
        }
        assert!(Instant::now() < end, "no button");
        pause(5);
    }
}

/// Counts the fingers that Windows took and that lay on our window. A round without any shows nothing.
fn touch(h: HWND) {
    // SAFETY: takes numbers.
    unsafe { InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) }.unwrap();
    let down = POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
    let touch = POINTER_INFO { pointerType: PT_TOUCH, pointerFlags: down, ..Default::default() };
    let mut in_the_way = BTreeSet::new();
    let judged = (0..3).any(|_| {
        let (mut ours, mut finger) = (0, POINTER_TOUCH_INFO::default());
        for (x, y) in points(h, 24) {
            finger.pointerInfo = POINTER_INFO { ptPixelLocation: POINT { x, y }, ..touch };
            // SAFETY: passed with its length.
            unsafe {
                let over = Some(GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT)).filter(|w| *w != h);
                match (InjectTouchInput(&[finger]), over.map(person::what)) {
                    (Ok(()), None) => ours += 1,
                    missed => drop(in_the_way.insert(format!("{missed:?}"))),
                }
                pause(12);
                finger.pointerInfo.pointerFlags = POINTER_FLAG_UP;
                let _ = InjectTouchInput(&[finger]);
            }
            pause(12);
        }
        ours > 0
    });
    println!("fingers that were refused, or came to another window: {in_the_way:#?}");
    assert!(judged, "no finger came to the window, three times over, so this test would prove nothing");
}

fn key(key: VIRTUAL_KEY, held: Option<VIRTUAL_KEY>) {
    let one = |key, up| {
        let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } },
        }
    };
    let mut all: Vec<INPUT> = held.iter().map(|k| one(*k, false)).collect();
    all.extend([one(key, false), one(key, true)]);
    all.extend(held.iter().map(|k| one(*k, true)));
    // SAFETY: passed with its size.
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

fn keys(_: HWND) {
    for k in [VK_RETURN, VK_SPACE, VK_Y, VK_A, VK_TAB, VK_SPACE, VK_RETURN, VK_ESCAPE] {
        key(k, None);
    }
    [VK_A, VK_Y, VK_O].into_iter().for_each(|k| key(k, Some(VK_MENU)));
    key(VK_RETURN, Some(VK_CONTROL));
    // Through everything that can have the focus, pressing each.
    for _ in 0..12 {
        key(VK_TAB, None);
        pause(20);
        key(VK_SPACE, None);
        pause(20);
    }
}

fn messages(h: HWND) -> Vec<(u32, usize, isize)> {
    let r = place(h);
    let at = |(x, y): (i32, i32)| ((y - r.top) << 16 | (x - r.left)) as isize;
    let clicks =
        points(h, 12).into_iter().flat_map(|p| [(WM_LBUTTONDOWN, 1, at(p)), (WM_LBUTTONUP, 0, at(p))]);
    let mut all: Vec<_> = clicks.collect();
    all.extend([VK_RETURN, VK_SPACE, VK_A, VK_Y].iter().flat_map(|k| {
        let k = usize::from(k.0);
        [(WM_KEYDOWN, k, 1), (WM_CHAR, k, 1), (WM_KEYUP, k, 1), (WM_SYSCHAR, k, 1)]
    }));
    all.extend([1, 2, 6, 7, 100, 101].map(|id| (WM_COMMAND, id, 0)));
    all.extend([
        (BM_CLICK, 0, 0),
        (WM_USER + 102, 101, 0),
        (WM_CLOSE, 0, 0),
        (WM_SYSCOMMAND, SC_CLOSE as usize, 0),
    ]);
    all
}

fn posted(h: HWND) {
    for (m, w, l) in messages(h) {
        // SAFETY: numbers only.
        let _ = unsafe { PostMessageW(Some(h), m, WPARAM(w), LPARAM(l)) };
    }
}

fn sent(h: HWND) {
    for (m, w, l) in messages(h) {
        // SAFETY: numbers only.
        unsafe { SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 200, None) };
    }
}

/// Real-looking input and messages at once: does a message pass for the input around it?
fn mixed(h: HWND) {
    std::thread::scope(|s| {
        let at = h.0 as isize;
        s.spawn(move || posted(HWND(at as _)));
        mouse(h);
    });
}

fn automation(h: HWND) {
    // SAFETY: ordinary calls.
    unsafe {
        let _ = CoIncrementMTAUsage();
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let root = api.ElementFromHandle(h).unwrap();
        let all = root.FindAll(TreeScope_Subtree, &api.CreateTrueCondition().unwrap()).unwrap();
        println!("     UI Automation sees {} thing(s): {:?}", all.Length().unwrap(), root.CurrentName());
        // From the inside out: the window itself would close.
        for i in (0..all.Length().unwrap()).rev() {
            let e = all.GetElement(i).unwrap();
            let _ = e.SetFocus();
            if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                let _ = p.Invoke();
            }
            if let Ok(p) =
                e.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)
            {
                let _ = p.DoDefaultAction();
                let _ = p.Select(1);
            }
            if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationWindowPattern>(UIA_WindowPatternId) {
                let _ = p.Close();
            }
        }
    }
}

/// Moves it, hides it, makes it see-through or another shape: the person would press something they
/// don't see.
fn disguised(h: HWND) -> Vec<&'static str> {
    let was = place(h);
    let mut through = Vec::new();
    // SAFETY: handles and numbers.
    unsafe {
        let style = || (GetWindowLongW(h, GWL_STYLE), GetWindowLongW(h, GWL_EXSTYLE));
        let own = style();
        let _ = SetWindowPos(h, None, 5, 5, 50, 50, SWP_NOACTIVATE);
        if place(h) != was {
            through.push("moved");
        }
        let _ = ShowWindow(h, SW_HIDE);
        if !IsWindowVisible(h).as_bool() {
            through.push("hidden");
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        SetWindowLongW(h, GWL_EXSTYLE, own.1 | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as i32);
        SetWindowLongW(h, GWL_STYLE, own.0 | WS_DISABLED.0 as i32);
        if style() != own {
            through.push("another style");
        }
        if SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA).is_ok() {
            through.push("see-through");
        }
        let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 {
            through.push("behind others");
        }
    }
    through
}

#[test]
#[ignore = "takes the mouse and the keyboard"]
fn no_program_answers_for_the_person() {
    let folder = std::env::temp_dir().join(format!("thirdhand-question-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // On Server 2025 GitHub's own agent has a terminal open from before the job, half a screen big.
    person::put_away();
    // These ways do work, on a window that takes them.
    let ordinary: [(&str, Way); 7] = [
        ("SendInput, mouse", mouse),
        ("SendInput, keys", |h| {
            in_front(h);
            keys(h);
        }),
        ("injected touch", |h| {
            in_front(h);
            touch(h);
        }),
        ("posted messages", |h| posted(go(h))),
        ("sent messages", |h| sent(go(h))),
        ("both at once", |h| mixed(go(h))),
        ("UI Automation", automation),
    ];
    for (name, way) in ordinary {
        let form = Program::start(&folder, "Contract.exe", "");
        way(window("ContractForm", Some("Contract")));
        // It notes one click after the other, and this button is far down.
        let end = Instant::now() + Duration::from_secs(10);
        while !form.wrote().contains("Go") && Instant::now() < end {
            pause(20);
        }
        println!("on an ordinary form, {name} told it {:?}", form.wrote().lines().collect::<Vec<_>>());
        assert!(form.wrote().contains("Go"), "{name} presses nothing here, so this test would prove nothing");
    }
    let mut through = Vec::new();
    let ways: [(&str, Way); 7] = [
        ("SendInput, mouse", mouse),
        ("SendInput, keys", keys),
        ("injected touch", touch),
        ("posted messages", posted),
        ("sent messages", sent),
        ("both at once", mixed),
        ("UI Automation", automation),
    ];
    // The question never has the front, so what isn't for it goes to whatever is there. That was the taskbar:
    // Tab and Space went from button to button there and started Edge, over the next tests.
    let someone = Program::start(&folder, "Someone.exe", "front");
    let theirs = window("ContractForm", Some("Someone's app"));
    person::put_away();
    // SAFETY: takes a handle and a number.
    let _ = unsafe { ShowWindowAsync(theirs, SW_MAXIMIZE) };
    for (name, way) in ways {
        in_front(theirs);
        let asker = Program::start(&folder, "thirdhand.exe", "ask");
        let h = window("thirdhand question", None);
        pause(1000);
        way(h);
        pause(300);
        let said = asker.wrote();
        // SAFETY: takes a handle.
        let there = unsafe { IsWindow(Some(h)) }.as_bool();
        println!("{name}: {}", if said.is_empty() && there { "no answer" } else { "GOT THROUGH" });
        if !said.is_empty() || !there {
            through.push(format!("{name}: {said:?}, still there: {there}"));
        }
    }
    let _asker = Program::start(&folder, "thirdhand.exe", "ask");
    let h = window("thirdhand question", None);
    pause(100);
    println!("what another program can do to its looks: {:?}", disguised(h));
    // And thirdhand's own hands.
    let hands = Windows::new();
    let found = hands.find("thirdhand");
    println!("thirdhand's own hands: {found:?}");
    if found.is_some_and(|a| a.kind != Kind::OffLimits) {
        through.push("thirdhand itself".to_owned());
    }
    assert!(someone.wrote().contains("key "), "the keys went elsewhere");
    assert!(through.is_empty(), "{through:#?}");
}

#[test]
#[ignore = "takes the mouse and the keyboard"]
fn typing_goes_on_and_answers_nothing() {
    let folder = std::env::temp_dir().join(format!("thirdhand-typing-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let someone = Program::start(&folder, "Someone.exe", "front");
    let theirs = window("ContractForm", Some("Someone's app"));
    person::put_away();
    in_front(theirs);
    let (mut asker, mut lost) = (None, 0);
    let typed = [VK_A, VK_SPACE, VK_RETURN, VK_Y];
    for n in 0..100 {
        if n == 10 {
            asker = Some(Program::start(&folder, "thirdhand.exe", "ask"));
        }
        key(typed[n % typed.len()], None);
        pause(20);
        // SAFETY: takes nothing.
        let front = unsafe { GetForegroundWindow() };
        if front != theirs {
            lost += 1;
            println!("key {n}: in front was {}", person::what(front));
        }
    }
    // SAFETY: the name outlives the call.
    let shown = unsafe { FindWindowW(w!("thirdhand question"), None) }.is_ok();
    let arrived = || someone.wrote().lines().filter(|l| l.starts_with("key")).count();
    // It writes each down, which takes it longer than the typing.
    let end = Instant::now() + Duration::from_secs(10);
    while arrived() < 100 && Instant::now() < end {
        pause(20);
    }
    let keys = arrived();
    println!("{keys} of 100 keys arrived; in front elsewhere {lost} times; the question was up: {shown}");
    let said = asker.map(|a| a.wrote());
    assert_eq!((keys, lost, shown, said.as_deref()), (100, 0, true, Some("")));
}
