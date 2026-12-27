//! The window that asks the person. Only their own hand on a mouse, a screen or a pen answers it.
//!
//! Every program of the same user may send this window messages, move it, or press keys and buttons in
//! the person's name. So a click counts only if Windows says that a device made it, if it began and
//! ended here, and if the window has stood uncovered where it was put for a while. No key answers: the
//! person may be typing. There are no controls inside, so there is nothing for a program to invoke.

use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

/// What became of a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pressed {
    /// Allow.
    Allow,
    /// Don't Allow.
    Dont,
    /// Neither, until it was over.
    Nothing,
    /// The window couldn't be shown.
    Unseen,
}

/// How long it has to stand before it can be answered. A click may already be on its way as it appears.
const NOT_YET: Duration = Duration::from_millis(700);
/// How often it looks whether it is over.
const LOOK: u32 = 30;
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_BORDER.0);
const EXTRA: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0);

struct Asking {
    heading: String,
    words: String,
    /// Where it stands on the screen, and where its two buttons are inside.
    place: RECT,
    allow: RECT,
    dont: RECT,
    fonts: (HFONT, HFONT),
    margin: i32,
    /// Since when it has stood as it should.
    since: Instant,
    ready: bool,
    down: Option<Pressed>,
    answer: Option<Pressed>,
}

thread_local! {
    /// Not kept with the window, where another program could change it.
    static ASKING: RefCell<Option<Asking>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Asking) -> T) -> Option<T> {
    // Some calls below make the system call back in here. Those find it taken and change nothing.
    ASKING.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

/// Whether the message being handled was made by the person's hand. Messages that were posted, and input
/// that a program made, say something else.
fn by_hand() -> bool {
    let mut source = INPUT_MESSAGE_SOURCE::default();
    // SAFETY: writes to a structure of ours.
    let known = unsafe { GetCurrentInputMessageSource(&mut source) }.is_ok();
    known && counts(source)
}

fn counts(source: INPUT_MESSAGE_SOURCE) -> bool {
    source.originId == IMO_HARDWARE && [IMDT_MOUSE, IMDT_TOUCH, IMDT_PEN].contains(&source.deviceType)
}

fn meets(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Whether it is all there to be read: shown, where it was put, in its own shape, under nothing.
fn stands(window: HWND, place: &RECT) -> bool {
    let mut now = RECT::default();
    // SAFETY: takes handles and writes to structures of ours.
    unsafe {
        let seen = IsWindowVisible(window).as_bool() && GetWindowRect(window, &mut now).is_ok();
        let style = (GetWindowLongW(window, GWL_STYLE) as u32, GetWindowLongW(window, GWL_EXSTYLE) as u32);
        let own = style.0 & STYLE.0 == STYLE.0 && style.1 & !WS_EX_WINDOWEDGE.0 == EXTRA.0;
        let whole = {
            let region = CreateRectRgn(0, 0, 0, 0);
            let kind = GetWindowRgn(window, region);
            let _ = DeleteObject(region.into());
            kind == RGN_ERROR
        };
        if !seen || now != *place || !own || !whole {
            return false;
        }
        let mut above = GetWindow(window, GW_HWNDPREV);
        while let Ok(other) = above {
            let (mut there, mut cloaked) = (RECT::default(), 0u32);
            let _ = DwmGetWindowAttribute(other, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            let shown = IsWindowVisible(other).as_bool() && cloaked == 0;
            if shown && GetWindowRect(other, &mut there).is_ok() && meets(&there, place) {
                return false;
            }
            above = GetWindow(other, GW_HWNDPREV);
        }
    }
    true
}

fn raise(window: HWND) {
    let still = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: takes a handle and numbers.
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, still) };
}

/// Every now and then: whether it still stands, and whether it can be answered now.
fn look(window: HWND) {
    let Some(place) = with(|a| a.place) else { return };
    let stands = stands(window, &place);
    let changed = with(|a| {
        if !stands {
            (a.since, a.down) = (Instant::now(), None);
        }
        let ready = a.since.elapsed() > NOT_YET;
        std::mem::replace(&mut a.ready, ready) != ready
    });
    if !stands {
        raise(window);
    }
    if changed == Some(true) {
        // SAFETY: takes a handle.
        let _ = unsafe { InvalidateRect(Some(window), None, true) };
    }
}

fn button(window: HWND, down: bool, at: LPARAM) {
    let hand = by_hand();
    let Some(place) = with(|a| a.place) else { return };
    let good = hand && stands(window, &place);
    let (x, y) = (i32::from(at.0 as i16), i32::from((at.0 >> 16) as i16));
    with(|a| {
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        let on =
            if inside(&a.allow) { Some(Pressed::Allow) } else { inside(&a.dont).then_some(Pressed::Dont) };
        let on = on.filter(|_| good && a.since.elapsed() > NOT_YET);
        if down {
            a.down = on;
        } else if a.down.take() == on && on.is_some() {
            a.answer = on;
        }
    });
}

fn paint(window: HWND) {
    let mut p = PAINTSTRUCT::default();
    // SAFETY: draws on what the system gives out for this, and gives it back.
    unsafe {
        let dc = BeginPaint(window, &mut p);
        let _ = SetBkMode(dc, TRANSPARENT);
        with(|a| {
            let width = a.place.right - a.place.left;
            let mut r = RECT { left: a.margin, top: a.margin, right: width - a.margin, bottom: a.dont.top };
            let mut write = |font: HFONT, text: &str| {
                SetTextColor(dc, COLORREF(GetSysColor(COLOR_WINDOWTEXT)));
                let was = SelectObject(dc, font.into());
                r.top += draw(dc, text, &mut { r }, DT_WORDBREAK) + a.margin / 2;
                SelectObject(dc, was);
            };
            write(a.fonts.0, &a.heading);
            write(a.fonts.1, &a.words);
            for (r, name, on) in [(a.allow, "Allow", a.ready), (a.dont, "Don’t Allow", true)] {
                let mut r = r;
                FillRect(dc, &r, GetSysColorBrush(COLOR_BTNFACE));
                FrameRect(dc, &r, GetSysColorBrush(COLOR_BTNSHADOW));
                SetTextColor(dc, COLORREF(GetSysColor(if on { COLOR_BTNTEXT } else { COLOR_GRAYTEXT })));
                let was = SelectObject(dc, a.fonts.1.into());
                draw(dc, name, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                SelectObject(dc, was);
            }
        });
        let _ = EndPaint(window, &p);
    }
}

fn draw(dc: HDC, text: &str, r: &mut RECT, how: DRAW_TEXT_FORMAT) -> i32 {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the text is passed with its length. An & in it is an &.
    unsafe { DrawTextW(dc, &mut text, r, how | DT_NOPREFIX) }
}

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let placed = || with(|_| ()).is_some();
    match message {
        WM_PAINT => paint(h),
        WM_TIMER => look(h),
        WM_LBUTTONDOWN => button(h, true, l),
        WM_LBUTTONUP => button(h, false, l),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // Closed by a program, since it offers people no such button.
        WM_CLOSE | WM_SYSCOMMAND => {}
        WM_WINDOWPOSCHANGING if placed() => {
            // SAFETY: comes with this message, and is ours to change. `raise` keeps the place as well.
            unsafe {
                let change = &mut *(l.0 as *mut WINDOWPOS);
                change.flags |= SWP_NOMOVE | SWP_NOSIZE;
                change.flags &= !SWP_HIDEWINDOW;
                change.hwndInsertAfter = HWND_TOPMOST;
            }
        }
        WM_STYLECHANGING if placed() => {
            // SAFETY: as above.
            unsafe { (*(l.0 as *mut STYLESTRUCT)).styleNew = (*(l.0 as *mut STYLESTRUCT)).styleOld };
        }
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(h, message, w, l) },
    }
    LRESULT(0)
}

/// The system's font for messages, plain or as a heading.
fn font(dpi: i32, heading: bool) -> HFONT {
    let size = if heading { 15 } else { 11 };
    let weight = if heading { FW_SEMIBOLD } else { FW_NORMAL }.0 as i32;
    let (set, out, clip) = (DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS);
    let height = -size * dpi / 72;
    // SAFETY: takes numbers and a name.
    unsafe {
        CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, set, out, clip, CLEARTYPE_QUALITY, 0, w!("Segoe UI"))
    }
}

/// Everything about the window but the window.
fn plan(heading: &str, words: &str) -> Asking {
    // SAFETY: takes nothing.
    let dpi = unsafe { GetDpiForSystem() }.max(96) as i32;
    let px = |n: i32| n * dpi / 96;
    let (margin, width) = (px(20), px(460));
    let fonts = (font(dpi, true), font(dpi, false));
    let mut height = margin;
    // SAFETY: measures on the screen's own surface, which is given back.
    unsafe {
        let dc = GetDC(None);
        for (font, text) in [(fonts.0, heading), (fonts.1, words)] {
            let was = SelectObject(dc, font.into());
            let mut r = RECT { left: margin, top: 0, right: width - margin, bottom: 0 };
            height += draw(dc, text, &mut r, DT_WORDBREAK | DT_CALCRECT) + margin / 2;
            SelectObject(dc, was);
        }
        ReleaseDC(None, dc);
    }
    let (wide, high) = (px(120), px(34));
    let row = |right: i32| RECT { left: right - wide, top: height, right, bottom: height + high };
    let (allow, dont) = (row(width - margin), row(width - margin - wide - margin / 2));
    let mut screen = RECT::default();
    // SAFETY: writes to a structure of ours.
    let _ = unsafe {
        let how = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut screen).cast()), how)
    };
    let left = (screen.left + screen.right - width) / 2;
    let top = screen.top + (screen.bottom - screen.top - height).max(0) / 4;
    let place = RECT { left, top, right: left + width, bottom: top + height + high + margin };
    let (heading, words) = (heading.to_owned(), words.to_owned());
    let since = Instant::now();
    Asking {
        heading,
        words,
        place,
        allow,
        dont,
        fonts,
        margin,
        since,
        ready: false,
        down: None,
        answer: None,
    }
}

/// Asks the person, and waits until they have answered or `over` is true. One question at a time.
pub fn confirm(heading: &str, words: &str, over: &dyn Fn() -> bool) -> Pressed {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = crate::lock(&ONE);
    if over() {
        return Pressed::Nothing;
    }
    let asking = plan(heading, words);
    let (r, fonts) = (asking.place, asking.fonts);
    // The whole question is the window's name, which is what a screen reader reads out.
    let name = HSTRING::from(format!("{heading}\n{words}"));
    // SAFETY: the window is this thread's, and gone when this ends. So are its fonts.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: w!("thirdhand question"),
            ..Default::default()
        };
        // Fails the second time, when it is there.
        RegisterClassW(&class);
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        let (none, of) = (None, Some(class.hInstance));
        let made = CreateWindowExW(
            EXTRA,
            class.lpszClassName,
            &name,
            STYLE,
            r.left,
            r.top,
            wide,
            high,
            none,
            None,
            of,
            None,
        );
        let answer = made.map_or(Pressed::Unseen, |window| {
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            ASKING.set(Some(asking));
            let _ = MessageBeep(MB_ICONWARNING);
            let answer = wait(window, over);
            ASKING.set(None);
            let _ = DestroyWindow(window);
            answer
        });
        let _ = (DeleteObject(fonts.0.into()), DeleteObject(fonts.1.into()));
        answer
    }
}

fn wait(window: HWND, over: &dyn Fn() -> bool) -> Pressed {
    let mut m = MSG::default();
    // SAFETY: the message lives here, and the window is this thread's.
    unsafe {
        if SetTimer(Some(window), 1, LOOK, None) == 0 {
            return Pressed::Unseen;
        }
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
            if let Some(answer) = with(|a| a.answer).flatten() {
                return answer;
            }
            if over() {
                return Pressed::Nothing;
            }
        }
    }
    Pressed::Unseen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_device_in_the_persons_hand_counts() {
        let from = |device, origin| counts(INPUT_MESSAGE_SOURCE { deviceType: device, originId: origin });
        assert!(from(IMDT_MOUSE, IMO_HARDWARE) && from(IMDT_TOUCH, IMO_HARDWARE));
        // Made by a program, by Windows, or posted.
        for origin in [IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE] {
            assert!(!from(IMDT_MOUSE, origin) && !from(IMDT_TOUCH, origin));
        }
        // Keys never answer.
        assert!(!from(IMDT_KEYBOARD, IMO_HARDWARE) && !from(IMDT_UNAVAILABLE, IMO_HARDWARE));
        assert!(!by_hand(), "no message at all");
    }
}
