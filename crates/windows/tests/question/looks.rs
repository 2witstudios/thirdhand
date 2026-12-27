//! How a window looks to other programs, and what they can change of that.

use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::place;

/// Moves it, hides it, makes it see-through or another shape: the person would press something they
/// don't see.
pub(crate) fn disguised(h: HWND) -> Vec<&'static str> {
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

pub(crate) fn title(h: HWND) -> String {
    let mut text = [0u16; 1000];
    // SAFETY: the buffer is passed with its length.
    let n = unsafe { GetWindowTextW(h, &mut text) } as usize;
    String::from_utf16_lossy(&text[..n])
}

pub(crate) fn described(h: HWND) -> String {
    let mut class = [0u16; 100];
    // SAFETY: the buffer is passed with its length.
    let n = unsafe { GetClassNameW(h, &mut class) } as usize;
    String::from_utf16_lossy(&class[..n])
}
