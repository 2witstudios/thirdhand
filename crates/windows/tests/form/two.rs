//! An app with two windows, each with a text: the agent works in "Contract", the person writes in "Theirs". Others open
//! when a button of the first asks for it.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const TEXT: i32 = 1;
/// The buttons. The first opens a window at once, the others 2.5 s later, the last as a dialog of its own window.
const NOW: usize = 2;
const LATER: usize = 3;
const DIALOG: usize = 4;
/// In the menu of each window. It works on whatever has the cursor in this app, as such commands do.
const CUT: usize = 5;
const EM_SETSEL: u32 = 0xB1;

fn child(window: HWND, class: PCWSTR, words: &str, style: u32, id: usize, y: i32) {
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style);
    let (words, plain) = (HSTRING::from(words), WINDOW_EX_STYLE(0));
    let x = if id == 0 { 10 } else { 100 };
    // SAFETY: the parent is ours, and the class is one of the system's.
    let _ = unsafe {
        let id = Some(HMENU(id as _));
        CreateWindowExW(plain, class, &words, style, x, y, 200, 24, Some(window), id, None, None)
    };
}

fn menu() -> windows::core::Result<HMENU> {
    // SAFETY: menus made here; each belongs to the next once added, the last to the window.
    unsafe {
        let (bar, edit) = (CreateMenu()?, CreatePopupMenu()?);
        AppendMenuW(edit, MF_STRING, CUT, w!("Cu&t"))?;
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

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        // SAFETY: a control of ours, or none.
        WM_SETFOCUS => unsafe {
            let _ = GetDlgItem(Some(h), TEXT).and_then(|text| SetFocus(Some(text)));
        },
        WM_COMMAND if w.0 == CUT => cut(h),
        WM_COMMAND if w.0 == NOW => drop(show("Now", "Now", "new words", (420, 240), None)),
        // SAFETY: a timer of this window's.
        WM_COMMAND if [LATER, DIALOG].contains(&w.0) => unsafe {
            SetTimer(Some(h), w.0, 2500, None);
        },
        WM_TIMER => {
            // SAFETY: as above.
            let _ = unsafe { KillTimer(Some(h), w.0) };
            let (name, owner) = if w.0 == DIALOG { ("Dialog", Some(h)) } else { ("Later", None) };
            show(name, name, "new words", (420, 460), owner);
        }
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(h, message, w, l) },
    }
    LRESULT(0)
}

pub(crate) fn run() {
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        lpszClassName: w!("ContractForm"),
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as _),
        ..Default::default()
    };
    // SAFETY: the windows and their class are this thread's, and live until the loop ends.
    unsafe { RegisterClassW(&class) };
    show("Theirs", "Letter", "their words", (20, 240), None);
    if let Some(window) = show("Contract", "Name", "", (20, 20), None) {
        for (n, words) in [(NOW, "Opens now"), (LATER, "Opens later"), (DIALOG, "Opens a dialog")] {
            child(window, w!("Button"), words, WS_TABSTOP.0, n, 10 + 30 * (n as i32 - 1));
        }
    }
    let mut m = MSG::default();
    // SAFETY: the message lives here.
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
