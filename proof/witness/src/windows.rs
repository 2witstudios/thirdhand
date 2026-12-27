use super::{KEYS, Mouse};
use std::ptr;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Threading::{OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        },
        UI::{
            Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_LCONTROL},
            WindowsAndMessaging::{EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, SetCursorPos},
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

/// The app with a menu open, if any.
pub fn menu() -> Option<String> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        let mut class = [0u16; 16];
        // SAFETY: the buffer is passed with its length, and `found` is the number below, alive throughout.
        unsafe {
            let n = GetClassNameW(window, &mut class) as usize;
            if IsWindowVisible(window).as_bool() && MENUS.contains(&String::from_utf16_lossy(&class[..n]).as_str()) {
                *(found.0 as *mut u32) = owner(window);
                return false.into();
            }
        }
        true.into()
    }
    let mut pid = 0u32;
    // SAFETY: the callback writes to `pid` only during this call. Ending the search early counts as an error.
    unsafe { EnumWindows(Some(each), LPARAM(&raw mut pid as isize)) }.ok();
    (pid != 0).then(|| name(pid))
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
