//! What the person does, and what they have in front.
// Each test program has its own copy, and none uses all of it.
#![allow(dead_code)]

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThread, GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, SetThreadPriority,
    THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, w};

pub(crate) fn run_of(window: HWND) -> Option<u64> {
    let mut pid = 0;
    // SAFETY: writes to a number of ours.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    (pid != 0).then_some(pid.into())
}

fn kind_of(window: HWND) -> String {
    let mut name = [0; 80];
    // SAFETY: the buffer is passed with its length; no window gives nothing.
    let n = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

/// The class of the window in front.
pub(crate) fn kind_in_front() -> String {
    // SAFETY: takes nothing.
    kind_of(unsafe { GetForegroundWindow() })
}

/// Whose window is in front. While Alt+Tab goes from one to the other, a window of Explorer's that nobody
/// sees is there for some 20 ms. It isn't what was chosen, and Alt+Tab pressed again then is lost.
pub(crate) fn in_front() -> Option<u64> {
    // Asked once: between two questions the front can change.
    // SAFETY: takes nothing.
    let window = unsafe { GetForegroundWindow() };
    run_of(window).filter(|_| kind_of(window) != STAGING)
}

/// Whose window they have chosen with Alt+Tab. Nothing while the list is up, or goes.
pub(crate) fn chosen() -> Option<u64> {
    // SAFETY: takes nothing.
    let window = unsafe { GetForegroundWindow() };
    run_of(window).filter(|_| ![STAGING, LIST].contains(&kind_of(window).as_str()))
}

pub(crate) fn choosing() -> bool {
    kind_in_front() == STAGING
}

const STAGING: &str = "ForegroundStaging";
const LIST: &str = "XamlExplorerHostIslandWindow";

/// All that says what stands in the way when a test fails.
pub(crate) fn what(window: HWND) -> String {
    let (mut place, mut name, mut size) = (RECT::default(), [0; 300], 300);
    // SAFETY: the buffers are passed with their length, and the handle is closed again.
    unsafe {
        let _ = GetWindowRect(window, &mut place);
        let run = u32::try_from(run_of(window).unwrap_or(0)).unwrap();
        if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, run) {
            let name = PWSTR(name.as_mut_ptr());
            let _ = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, name, &mut size);
            let _ = CloseHandle(process);
        }
    }
    let program = String::from_utf16_lossy(&name);
    let program = program.trim_end_matches('\0').rsplit('\\').next().unwrap().to_owned();
    format!("{} of {program} at {:?}", kind_of(window), (place.left, place.top, place.right, place.bottom))
}

pub(crate) fn what_is_in_front() -> String {
    // SAFETY: takes nothing.
    what(unsafe { GetForegroundWindow() })
}

pub(crate) fn title_in_front() -> String {
    let mut name = [0; 80];
    // SAFETY: the buffer is passed with its length; no window gives nothing.
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut name) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

pub(crate) fn close(title: &str) {
    // SAFETY: the name outlives the call, and the message carries nothing.
    unsafe {
        if let Ok(window) = FindWindowW(None, &HSTRING::from(title)) {
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Minimises all that a hosted machine has open besides the apps of the tests: a terminal, its own setup, a
/// dialog for an account. They would lie over ours, and Alt+Tab goes to them.
pub(crate) fn put_away() {
    // The start menu and the search open themselves now and then. They close with this key alone.
    if kind_in_front() == "Windows.UI.Core.CoreWindow" {
        tap(VK_ESCAPE);
    }
    let stays =
        ["ContractForm", "Progman", "WorkerW", "Shell_TrayWnd", "Windows.UI.Core.CoreWindow", LIST, STAGING];
    let mut last = None;
    // SAFETY: takes handles.
    while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
        // SAFETY: takes a handle and a number.
        unsafe {
            let open = IsWindowVisible(next).as_bool() && !IsIconic(next).as_bool();
            // Only one that is shown is asked for its name: in the same process that waits for its thread, and a test hangs the icon's.
            if open && GetWindowTextLengthW(next) > 0 && !stays.contains(&kind_of(next).as_str()) {
                let _ = ShowWindowAsync(next, SW_MINIMIZE);
            }
        }
        last = Some(next);
    }
}

/// Whether the list of Alt+Tab is still up.
pub(crate) fn switching() -> bool {
    kind_in_front() == LIST
}

/// A click at a place on the screen.
pub(crate) fn click((x, y): (i32, i32)) {
    let click = [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP].map(|does| {
        let mi = MOUSEINPUT { dwFlags: does, ..Default::default() };
        INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
    });
    // SAFETY: passed with its size.
    unsafe {
        let _ = SetCursorPos(x, y);
        SendInput(&click, size_of::<INPUT>() as i32);
    }
}

/// A click of the person's, near the lower right corner, where the form has nothing.
pub(crate) fn click_in(window: HWND) {
    let mut place = RECT::default();
    // SAFETY: the rectangle lives here.
    unsafe {
        GetWindowRect(window, &mut place).unwrap();
        let spot = POINT { x: place.right - 20, y: place.bottom - 20 };
        let there = GetAncestor(WindowFromPoint(spot), GA_ROOT);
        assert!(there == window, "a {} lies over it", what(there));
        click((spot.x, spot.y));
    }
}

/// The thread of this program that hears of the front, and of what the person does.
pub(crate) fn ears() -> u32 {
    let mut last = None;
    loop {
        // SAFETY: the name outlives the call.
        let ears = unsafe { FindWindowExW(Some(HWND_MESSAGE), last, w!("thirdhand ears"), None) }.unwrap();
        let mut pid = 0;
        // SAFETY: the number is written here.
        let thread = unsafe { GetWindowThreadProcessId(ears, Some(&mut pid)) };
        if pid == std::process::id() {
            return thread;
        }
        last = Some(ears);
    }
}

/// The pointer goes there, and nothing is pressed.
pub(crate) fn point_at(window: HWND) {
    let mut place = RECT::default();
    // SAFETY: the rectangle lives here.
    unsafe {
        GetWindowRect(window, &mut place).unwrap();
        let _ = SetCursorPos(place.right - 20, place.bottom - 20);
    }
}

fn button(does: MOUSE_EVENT_FLAGS) {
    let mi = MOUSEINPUT { dwFlags: does, ..Default::default() };
    // SAFETY: passed with its size.
    unsafe {
        SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }], size_of::<INPUT>() as i32)
    };
}

/// A button goes down in one window and stays so, while the pointer goes on over another.
pub(crate) fn hold_over(from: HWND, to: HWND) {
    point_at(from);
    button(MOUSEEVENTF_LEFTDOWN);
    point_at(to);
}

/// They move the mouse a little, back and forth, while this is done.
pub(crate) fn moving<T>(does: impl FnOnce() -> T) -> T {
    let over = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let mut dx = 1;
            while !over.load(std::sync::atomic::Ordering::SeqCst) {
                let mi = MOUSEINPUT { dx, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() };
                let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
                // SAFETY: passed with its size.
                unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
                dx = -dx;
                std::thread::park_timeout(std::time::Duration::from_millis(5));
            }
        });
        let done = does();
        over.store(true, std::sync::atomic::Ordering::SeqCst);
        done
    })
}

/// As thirdhand sends it after a step.
pub(crate) fn move_by_nothing() {
    button(MOUSEEVENTF_MOVE);
}

pub(crate) fn drop_it() {
    button(MOUSEEVENTF_LEFTUP);
}

/// A click on the taskbar where it has nothing: between the apps in the middle and the clock.
pub(crate) fn click_beside_the_apps() {
    let mut bar = RECT::default();
    // SAFETY: the name outlives the call, and the rectangle lives here.
    unsafe { GetWindowRect(FindWindowW(w!("Shell_TrayWnd"), None).unwrap(), &mut bar) }.unwrap();
    click(((bar.right - bar.left) * 72 / 100, (bar.top + bar.bottom) / 2));
}

/// A click on an app's button on the taskbar.
pub(crate) fn click_on_the_taskbar(app: &str) {
    click(on_the_taskbar(app));
}

/// The buttons on the taskbar, from left to right.
fn buttons() -> Vec<IUIAutomationElement> {
    // SAFETY: ordinary calls on this thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let system: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let bar = system.ElementFromHandle(FindWindowW(w!("Shell_TrayWnd"), None).unwrap()).unwrap();
        let button = VARIANT::from(UIA_ButtonControlTypeId.0);
        let button = system.CreatePropertyCondition(UIA_ControlTypePropertyId, &button).unwrap();
        let all = bar.FindAll(TreeScope_Descendants, &button).unwrap();
        (0..all.Length().unwrap()).map(|n| all.GetElement(n).unwrap()).collect()
    }
}

/// The key that goes with the Windows key for this app: the apps' buttons are counted from the left.
pub(crate) fn number_on_the_taskbar(app: &str) -> VIRTUAL_KEY {
    // SAFETY: ordinary calls.
    let is = |e: &IUIAutomationElement| unsafe { (e.CurrentAutomationId(), e.CurrentName()) };
    let all: Vec<_> = buttons()
        .iter()
        .map(is)
        .map(|(id, name)| (id.unwrap().to_string(), name.unwrap().to_string()))
        .collect();
    let apps = all.iter().filter(|(id, _)| id.starts_with("Appid: "));
    let n = apps.map(|(_, name)| name).position(|name| name.starts_with(app));
    assert!(n.is_some_and(|n| n < 9), "{app} has no number: {all:?}");
    VIRTUAL_KEY(VK_1.0 + u16::try_from(n.unwrap()).unwrap())
}

/// Where the taskbar has the button of this name.
pub(crate) fn on_the_taskbar(app: &str) -> (i32, i32) {
    let all = buttons();
    // SAFETY: ordinary calls.
    unsafe {
        let called = |e: &IUIAutomationElement| e.CurrentName().unwrap_or_default().to_string();
        let one = all.iter().find(|e| called(e).starts_with(app));
        assert!(one.is_some(), "only {:?}", all.iter().map(called).collect::<Vec<_>>());
        // The buttons move while another window comes or goes.
        let place = || one.unwrap().CurrentBoundingRectangle().unwrap();
        let (mut last, mut same) = (place(), 0);
        while same < 20 {
            std::thread::park_timeout(std::time::Duration::from_millis(20));
            let now = place();
            same = if now == last { same + 1 } else { 0 };
            last = now;
        }
        ((last.left + last.right) / 2, (last.top + last.bottom) / 2)
    }
}

pub(crate) fn minimised(window: HWND) -> bool {
    // SAFETY: takes a handle.
    unsafe { IsIconic(window) }.as_bool()
}

/// Back on the screen, behind whatever is in front.
pub(crate) fn put_back(window: HWND) {
    if minimised(window) {
        // SAFETY: takes a handle and a number.
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
    }
}

pub(crate) fn switch_to(window: HWND) {
    // SAFETY: ordinary calls. The threads are parted again.
    unsafe {
        let (me, them) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
        let _ = AttachThreadInput(me, them, true);
        let _ = BringWindowToTop(window);
        let _ = SetForegroundWindow(window);
        let _ = AttachThreadInput(me, them, false);
    }
}

/// What marks thirdhand's own keys (`src/ears.rs`).
#[allow(dead_code)]
const OURS: usize = 0x3368_6E64;

/// A key that isn't the person's for thirdhand.
#[allow(dead_code)]
pub(crate) fn unseen(key: VIRTUAL_KEY) {
    for flags in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
        let ki = KEYBDINPUT { wVk: key, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() };
        let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } };
        // SAFETY: the input is passed with its size.
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    }
}

/// An app comes by itself, whenever that is: Windows lets the one come that had the last key.
#[allow(dead_code)]
pub(crate) fn comes(window: HWND) -> bool {
    unseen(VK_MENU);
    to_front(window)
}

/// As an app does by itself. Whether Windows let it.
#[allow(dead_code)]
pub(crate) fn to_front(window: HWND) -> bool {
    // SAFETY: takes a handle.
    unsafe { SetForegroundWindow(window) }.as_bool()
}

pub(crate) fn press(key: VIRTUAL_KEY, up: bool) {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    let ki = KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() };
    let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } };
    // SAFETY: the input is passed with its size.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

/// A thread that plays the person waits for no other: what it looks for is there for some milliseconds.
pub(crate) fn goes_first() {
    // SAFETY: about this thread alone.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

pub(crate) fn tap(key: VIRTUAL_KEY) {
    press(key, false);
    press(key, true);
}

/// A form's window, by its process. While another comes forward Windows can lose its place in the list, and ends it early.
pub(crate) fn shown(run: u64) -> HWND {
    (0..100).find_map(|_| if_shown(run)).unwrap()
}

/// Whether its app looks at messages.
pub(crate) fn answers(window: HWND) -> bool {
    // SAFETY: a message without content, which nothing is done with.
    unsafe { SendMessageTimeoutW(window, WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, None) }.0 != 0
}

pub(crate) fn if_shown(run: u64) -> Option<HWND> {
    let mut last = None;
    loop {
        // SAFETY: the name outlives the call.
        let next = unsafe { FindWindowExW(None, last, w!("ContractForm"), None) }.ok()?;
        // SAFETY: takes a handle.
        let visible = unsafe { IsWindowVisible(next) }.as_bool();
        if visible && run_of(next) == Some(run) {
            return Some(next);
        }
        last = Some(next);
    }
}

/// Whether Windows would let this program bring a window forward. If so, the right is with it from now on.
pub(crate) fn may_come_forward() -> bool {
    // SAFETY: takes a number.
    unsafe { AllowSetForegroundWindow(std::process::id()) }.is_ok()
}

/// When the system last noted any input, in its milliseconds.
pub(crate) fn last_input() -> u32 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: the structure says its own size.
    unsafe { GetLastInputInfo(&mut last) }.ok().unwrap();
    last.dwTime
}
