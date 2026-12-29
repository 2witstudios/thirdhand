//! An app that draws its text itself. The window has the cursor and names nothing in it, as a password field of Java's Swing
//! does too. It writes down every key that reaches it, and Return sends the text.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_BACK, VK_CONTROL, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::form::told;

thread_local!(static TEXT: RefCell<String> = RefCell::new("their draft".to_owned()));

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_KEYDOWN if w.0 != usize::from(VK_CONTROL.0) => {
            // SAFETY: takes a number.
            let held = if unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0 { "ctrl+" } else { "" };
            told(&format!("key {held}{}", w.0));
            if w.0 == usize::from(VK_RETURN.0) {
                told(&format!("sent {}", TEXT.take()));
            }
        }
        WM_CHAR => {
            TEXT.with_borrow_mut(|text| match u32::try_from(w.0).ok().and_then(char::from_u32) {
                Some(c) if c as u16 == VK_BACK.0 => drop(text.pop()),
                Some(c) if !c.is_control() => text.push(c),
                _ => {}
            });
            // SAFETY: a window of ours.
            let _ = unsafe { InvalidateRect(Some(h), None, true) };
        }
        WM_COMMAND => {
            told("Go");
            // SAFETY: a window of ours.
            let _ = unsafe { SetFocus(Some(h)) };
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let mut place = RECT { left: 10, top: 10, right: 340, bottom: 40 };
            let mut words: Vec<u16> = TEXT.with_borrow(|text| text.encode_utf16().collect());
            // SAFETY: a window of ours, and all of it lives here.
            unsafe {
                let on = BeginPaint(h, &mut paint);
                DrawTextW(on, &mut words, &mut place, DT_LEFT);
                let _ = EndPaint(h, &paint);
            }
        }
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(h, message, w, l) },
    }
    LRESULT(0)
}

pub(crate) fn run() {
    let (class, plain) = (w!("ContractForm"), WINDOW_EX_STYLE(0));
    let kind = WNDCLASSW {
        lpfnWndProc: Some(proc),
        lpszClassName: class,
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as _),
        ..Default::default()
    };
    let (style, inside) = (WS_OVERLAPPEDWINDOW, WS_CHILD | WS_VISIBLE);
    // SAFETY: the window and its class are this thread's, and live until the loop ends.
    unsafe {
        RegisterClassW(&kind);
        let title = w!("Contract");
        let Ok(window) =
            CreateWindowExW(plain, class, title, style, 20, 20, 360, 200, None, None, None, None)
        else {
            return;
        };
        let id = Some(HMENU(2 as _));
        let _ = CreateWindowExW(
            plain,
            w!("Button"),
            w!("Go"),
            inside,
            100,
            60,
            80,
            24,
            Some(window),
            id,
            None,
            None,
        );
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let mut m = MSG::default();
        while IsWindow(Some(window)).as_bool() && GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
