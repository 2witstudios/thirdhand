//! An app with two windows, each with a text: the agent works in "Contract", the person writes in "Theirs". Others open
//! when a button of the first asks for it. Control+N opens one more, Control+W closes the one with the cursor and brings
//! "Theirs" forward, and Return writes "done". The first has a password too, and says so once that is changed.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const TEXT: i32 = 1;
/// The buttons. The first opens a window at once, the others 2.5 s later, the last as a dialog of its own window.
const NOW: usize = 2;
const LATER: usize = 3;
const DIALOG: usize = 4;
/// In the window that opens at once: closes it, and brings "Theirs" forward.
const CLOSES: usize = 6;
/// In the menu of each window. It works on whatever has the cursor in this app, as such commands do.
const CUT: usize = 5;
/// In the menu too, as text goes in with most apps.
const PASTE: usize = 7;
/// The password, in the agent's window.
const SECRET: usize = 8;
const WM_SECRET: u32 = WM_APP + 1;
const EM_SETSEL: u32 = 0xB1;

fn child(window: HWND, class: PCWSTR, words: &str, style: u32, id: usize, y: i32) {
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style);
    let (words, plain) = (HSTRING::from(words), WINDOW_EX_STYLE(0));
    let (x, width) = if [0, SECRET].contains(&id) { (10, 80) } else { (100, 200) };
    // SAFETY: the parent is ours, and the class is one of the system's.
    let _ = unsafe {
        let id = Some(HMENU(id as _));
        CreateWindowExW(plain, class, &words, style, x, y, width, 24, Some(window), id, None, None)
    };
}

fn menu() -> windows::core::Result<HMENU> {
    // SAFETY: menus made here; each belongs to the next once added, the last to the window.
    unsafe {
        let (bar, edit) = (CreateMenu()?, CreatePopupMenu()?);
        AppendMenuW(edit, MF_STRING, CUT, w!("Cu&t"))?;
        AppendMenuW(edit, MF_STRING, PASTE, w!("&Paste\tCtrl+V"))?;
        AppendMenuW(bar, MF_POPUP, edit.0 as usize, w!("&Edit"))?;
        Ok(bar)
    }
}

fn cut(window: HWND) {
    // SAFETY: controls of ours, or none, and numbers.
    unsafe {
        let text = Some(GetFocus()).filter(|f| !f.is_invalid()).or(GetDlgItem(Some(window), TEXT).ok());
        if let Some(text) = text {
            SendMessageW(text, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            SendMessageW(text, WM_CLEAR, None, None);
        }
    }
}

/// Into what has the cursor, wherever that is.
fn paste(window: HWND) {
    // SAFETY: a control of ours, or none, and no numbers.
    unsafe {
        let text = Some(GetFocus()).filter(|f| !f.is_invalid()).or(GetDlgItem(Some(window), TEXT).ok());
        text.map(|text| SendMessageW(text, WM_PASTE, None, None));
    }
}

/// A window with one text, named by the word before it.
fn show(title: &str, label: &str, words: &str, at: (i32, i32), owner: Option<HWND>) -> Option<HWND> {
    let (style, plain) = (WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0));
    let (class, title) = (w!("ContractForm"), HSTRING::from(title));
    // SAFETY: the class is registered, and the words outlive the call.
    let window = unsafe {
        CreateWindowExW(plain, class, &title, style, at.0, at.1, 360, 200, owner, menu().ok(), None, None)
            .ok()?
    };
    child(window, w!("Static"), label, 0, 0, 10);
    child(window, w!("Edit"), words, WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32, TEXT as usize, 10);
    // SAFETY: a window of ours.
    let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
    Some(window)
}

/// Whether the password has the cursor.
static IN_SECRET: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        // SAFETY: a control of ours, or none.
        WM_SETFOCUS => unsafe {
            let secret = GetDlgItem(Some(h), SECRET as i32).ok().filter(|_| IN_SECRET.load(SeqCst));
            let _ =
                secret.map_or_else(|| GetDlgItem(Some(h), TEXT), Ok).and_then(|text| SetFocus(Some(text)));
        },
        WM_COMMAND if w.0 & 0xFFFF == SECRET => match (w.0 >> 16) as u32 {
            EN_SETFOCUS => IN_SECRET.store(true, SeqCst),
            // Not when the whole window loses it: then it comes back to where it was.
            // SAFETY: takes nothing.
            EN_KILLFOCUS if unsafe { GetForegroundWindow() } == h => IN_SECRET.store(false, SeqCst),
            // SAFETY: a control of ours, and the words outlive the call.
            EN_CHANGE => drop(unsafe { SetDlgItemTextW(h, TEXT, w!("the password changed")) }),
            _ => {}
        },
        WM_COMMAND if w.0 == PASTE => paste(h),
        WM_COMMAND if w.0 == CUT => cut(h),
        WM_COMMAND if w.0 == NOW => {
            if let Some(new) = show("Now", "Now", "new words", (420, 240), None) {
                child(new, w!("Button"), "Closes", WS_TABSTOP.0, CLOSES, 40);
            }
        }
        WM_COMMAND if w.0 == CLOSES => close(h),
        // SAFETY: a timer of this window's.
        WM_COMMAND if [LATER, DIALOG].contains(&w.0) => unsafe {
            SetTimer(Some(h), w.0, 2500, None);
        },
        // The test asks for this window.
        // SAFETY: a window of ours.
        WM_APP => drop(unsafe { SetForegroundWindow(h) }),
        // The app moves its own cursor into the password.
        // SAFETY: a control of ours.
        WM_SECRET => drop(unsafe { GetDlgItem(Some(h), SECRET as i32).and_then(|s| SetFocus(Some(s))) }),
        WM_TIMER => {
            // SAFETY: as above.
            let _ = unsafe { KillTimer(Some(h), w.0) };
            let (name, words, owner) =
                if w.0 == DIALOG { ("Dialog", "", Some(h)) } else { ("Later", "new words", None) };
            let new = show(name, name, words, (420, 460), owner);
            // It takes the front only from another window of this app.
            // SAFETY: windows of ours.
            unsafe {
                if GetAncestor(GetFocus(), GA_ROOT) == GetForegroundWindow() {
                    let _ = new.map(|w| SetForegroundWindow(w));
                }
            }
        }
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(h, message, w, l) },
    }
    LRESULT(0)
}

fn close(window: HWND) {
    // SAFETY: windows of ours, and the names outlive the calls.
    unsafe {
        let _ = DestroyWindow(window);
        let _ = FindWindowW(w!("ContractForm"), w!("Theirs")).map(|w| SetForegroundWindow(w));
    }
}

/// Whether the key was one of the app's own.
fn key(m: &MSG) -> bool {
    // SAFETY: takes a number and handles of ours.
    let (control, window) = unsafe { (GetKeyState(VK_CONTROL.0.into()) < 0, GetAncestor(m.hwnd, GA_ROOT)) };
    let key = (m.message == WM_KEYDOWN).then_some((control, m.wParam.0 as u8));
    match key {
        Some((true, b'N')) => {
            // SAFETY: a window of ours.
            let _ = show("New", "New", "", (420, 20), None).map(|new| unsafe { SetForegroundWindow(new) });
        }
        Some((true, b'W')) => close(window),
        // SAFETY: as above.
        Some((false, k)) if u16::from(k) == VK_RETURN.0 => unsafe {
            let _ = GetDlgItem(Some(window), TEXT).and_then(|text| SetWindowTextW(text, w!("done")));
        },
        _ => return false,
    }
    true
}

/// Only the agent's window, with what was in it the last time.
pub(crate) fn alone(words: &str) {
    ready();
    last(show("Contract", "Name", words, (20, 20), None));
}

pub(crate) fn run() {
    ready();
    show("Theirs", "Letter", "their words", (20, 240), None);
    if let Some(window) = show("Contract", "Name", "", (20, 20), None) {
        child(window, w!("Edit"), "hunter2", WS_BORDER.0 | ES_PASSWORD as u32, SECRET, 70);
        for (n, words) in [(NOW, "Opens now"), (LATER, "Opens later"), (DIALOG, "Opens a dialog")] {
            child(window, w!("Button"), words, WS_TABSTOP.0, n, 10 + 30 * (n as i32 - 1));
        }
    }
    last(None);
}

fn ready() {
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        lpszClassName: w!("ContractForm"),
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as _),
        ..Default::default()
    };
    // SAFETY: the windows and their class are this thread's, and live until the loop ends.
    unsafe { RegisterClassW(&class) };
}

/// Goes on until this window is closed.
fn last(only: Option<HWND>) {
    let mut m = MSG::default();
    // SAFETY: the message lives here.
    unsafe {
        while only.is_none_or(|w| IsWindow(Some(w)).as_bool()) && GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if !key(&m) {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}
