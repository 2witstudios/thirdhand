use super::{KEYS, Lying, Mouse};
use std::ptr;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Threading::{OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        },
        UI::{
            Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_LCONTROL},
            WindowsAndMessaging::{EnumWindows, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos, WS_EX_NOACTIVATE, WS_EX_TOPMOST},
        },
    },
    core::{BOOL, PWSTR},
};

/// Clipboard text as UTF-16.
const TEXT: u32 = 13;
/// The classes of an open menu, and of the open list of a pop-up. Both lie over every window.
const MENUS: [&str; 2] = ["#32768", "ComboLBox"];

fn send(input: INPUT) {
    // SAFETY: one whole input, with its own size.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

/// Presses and releases a key, with Ctrl if asked.
pub fn key(c: char, command: bool) {
    let code = VIRTUAL_KEY(KEYS.iter().find(|k| k.0 == c).map_or(' ', |k| k.0).to_ascii_uppercase() as u16);
    let post = |code: VIRTUAL_KEY, up: bool| {
        // SAFETY: only looks up a number.
        let scan = unsafe { MapVirtualKeyW(code.0.into(), MAPVK_VK_TO_VSC) } as u16;
        let ki = KEYBDINPUT { wVk: code, wScan: scan, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 };
        send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
    };
    if command {
        post(VK_LCONTROL, false);
    }
    post(code, false);
    post(code, true);
    if command {
        post(VK_LCONTROL, true);
    }
}

pub fn mouse(what: Mouse, x: i32, y: i32) {
    let flags = match what {
        Mouse::Move | Mouse::Drag => {
            // SAFETY: takes two numbers.
            unsafe { SetCursorPos(x, y) }.ok();
            return;
        }
        Mouse::Down => MOUSEEVENTF_LEFTDOWN,
        Mouse::Up => MOUSEEVENTF_LEFTUP,
    };
    let mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } });
}

pub fn pointer() -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: writes to the point passed.
    unsafe { GetCursorPos(&mut at) }.ok();
    (at.x, at.y)
}

fn owner(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: writes to the number passed; a window that is gone gives 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

/// The process in front.
pub fn front() -> u32 {
    // SAFETY: takes nothing.
    owner(unsafe { GetForegroundWindow() })
}

pub fn name(pid: u32) -> String {
    let mut path = [0u16; 600];
    let mut length = path.len() as u32;
    // SAFETY: the buffer and its length belong together, and the handle is closed once.
    let read = unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).and_then(|process| {
            let done = QueryFullProcessImageNameW(process, PROCESS_NAME_FORMAT(0), PWSTR(path.as_mut_ptr()), &mut length);
            CloseHandle(process).ok();
            done
        })
    };
    let path = String::from_utf16_lossy(&path[..length as usize]);
    if read.is_err() { format!("process {pid}") } else { path.rsplit('\\').next().unwrap_or("").to_string() }
}

/// The windows that are on screen, front to back.
fn shown() -> Vec<HWND> {
    unsafe extern "system" fn each(window: HWND, all: LPARAM) -> BOOL {
        let mut hidden = 0u32;
        // SAFETY: `all` is the list below, alive throughout, and the answer is as long as it says.
        unsafe {
            // A Store app that isn't running still has a window, which only Windows' own compositor knows to be hidden.
            DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut hidden).cast(), size_of::<u32>() as u32).ok();
            if IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() && hidden == 0 {
                (*(all.0 as *mut Vec<HWND>)).push(window);
            }
        }
        true.into()
    }
    let mut all = Vec::new();
    // SAFETY: the callback writes to `all` only during this call.
    unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) }.ok();
    all
}

pub fn windows(ours: [u32; 2]) -> Lying {
    let (mut menu, mut cover, mut own) = (0, 0, Vec::new());
    let mut above: Vec<(RECT, u32)> = Vec::new();
    for window in shown() {
        let (mut class, mut area, pid) = ([0u16; 16], RECT::default(), owner(window));
        // SAFETY: each writes only to the buffer passed, which has a length of its own.
        let (class, style) = unsafe {
            GetWindowRect(window, &mut area).ok();
            let n = GetClassNameW(window, &mut class) as usize;
            (String::from_utf16_lossy(&class[..n]), GetWindowLongW(window, GWL_EXSTYLE) as u32)
        };
        if MENUS.contains(&class.as_str()) {
            menu = if menu == 0 { pid } else { menu };
        } else if ours.contains(&pid) {
            // winit has one in each process that never takes keys or clicks.
            if style & WS_EX_NOACTIVATE.0 == 0 {
                own.push((pid, area.top));
            }
            let over = above.iter().find(|(a, _)| a.left < area.right && area.left < a.right && a.top < area.bottom && area.top < a.bottom);
            cover = if cover == 0 { over.map_or(0, |o| o.1) } else { cover };
        } else if style & WS_EX_TOPMOST.0 == 0 {
            above.push((area, pid));
        }
    }
    let named = |pid| (pid != 0).then(|| name(pid));
    Lying { menu: named(menu), cover: named(cover), own }
}

/// The watcher isn't held up here.
pub fn first_in_line() {}

/// Windows opens a new window on top.
pub fn raise() {}

/// Nobody has to allow it here.
pub fn may_send() -> bool {
    true
}

pub fn clipboard_changes() -> i64 {
    // SAFETY: takes nothing.
    unsafe { GetClipboardSequenceNumber() }.into()
}

pub fn copy(text: &str) {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the block is as long as what is written to it, and the clipboard owns it afterwards.
    unsafe {
        if OpenClipboard(None).is_ok() {
            EmptyClipboard().ok();
            if let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
                ptr::copy_nonoverlapping(units.as_ptr(), GlobalLock(block).cast(), units.len());
                GlobalUnlock(block).ok();
                SetClipboardData(TEXT, Some(HANDLE(block.0))).ok();
            }
            CloseClipboard().ok();
        }
    }
}

pub fn paste() -> String {
    // SAFETY: the clipboard's text ends with a zero and isn't freed while it is open.
    unsafe {
        if OpenClipboard(None).is_err() {
            return "(the clipboard was in use)".into();
        }
        let text = GetClipboardData(TEXT).map(|block| {
            let block = windows::Win32::Foundation::HGLOBAL(block.0);
            let text = PWSTR(GlobalLock(block).cast()).to_string().unwrap_or_default();
            GlobalUnlock(block).ok();
            text
        });
        CloseClipboard().ok();
        text.unwrap_or_default()
    }
}
