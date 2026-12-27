//! What the person does, and what they have in front.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub(crate) fn run_of(window: HWND) -> Option<u64> {
    let mut pid = 0;
    // SAFETY: writes to a number of ours.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    (pid != 0).then_some(pid.into())
}

/// The class of the window in front.
pub(crate) fn kind_in_front() -> String {
    let mut name = [0; 80];
    // SAFETY: the buffer is passed with its length; no window gives nothing.
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

/// Whose window is in front. While Alt+Tab goes from one to the other, a window of Explorer's that nobody
/// sees is there for some 20 ms. It isn't what was chosen, and Alt+Tab pressed again then is lost.
pub(crate) fn in_front() -> Option<u64> {
    // SAFETY: takes nothing.
    let run = run_of(unsafe { GetForegroundWindow() });
    run.filter(|_| !choosing())
}

pub(crate) fn choosing() -> bool {
    kind_in_front() == "ForegroundStaging"
}

/// Whose windows Alt+Tab goes through, in its order: that of the desktop, from the top.
pub(crate) fn in_order() -> Vec<u64> {
    let mut runs = Vec::new();
    // SAFETY: calls that take a handle and write to numbers of ours. A window that has gone ends it.
    unsafe {
        let mut next = GetTopWindow(None);
        while let Ok(window) = next {
            let mut cloaked = 0u32;
            let to = std::ptr::from_mut(&mut cloaked).cast();
            let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, to, size_of::<u32>() as u32);
            let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0);
            let owned = GetWindow(window, GW_OWNER).is_ok();
            let seen = IsWindowVisible(window).as_bool() && cloaked == 0 && GetWindowTextLengthW(window) > 0;
            if seen && !owned && tool == 0 {
                runs.extend(run_of(window));
            }
            next = GetWindow(window, GW_HWNDNEXT);
        }
    }
    runs
}

/// A click of the person's, near the lower right corner, where the form has nothing.
pub(crate) fn click_in(window: HWND) {
    let mut place = RECT::default();
    let press = |flags| {
        let mi = MOUSEINPUT { dwFlags: flags, ..Default::default() };
        INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
    };
    let click = [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP].map(press);
    // SAFETY: the rectangle lives here, and the input is passed with its size.
    unsafe {
        GetWindowRect(window, &mut place).unwrap();
        SetCursorPos(place.right - 20, place.bottom - 20).unwrap();
        SendInput(&click, size_of::<INPUT>() as i32);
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

pub(crate) fn press(key: VIRTUAL_KEY, up: bool) {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    let ki = KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() };
    let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } };
    // SAFETY: the input is passed with its size.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

/// A form's window, by its process.
pub(crate) fn shown(run: u64) -> HWND {
    let mut last = None;
    loop {
        // SAFETY: the name outlives the call.
        let next = unsafe { FindWindowExW(None, last, w!("ContractForm"), None) }.unwrap();
        // SAFETY: takes a handle.
        let visible = unsafe { IsWindowVisible(next) }.as_bool();
        if visible && run_of(next) == Some(run) {
            return next;
        }
        last = Some(next);
    }
}
