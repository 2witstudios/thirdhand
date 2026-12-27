//! The window that asks the person. Only their own hand on a mouse, a screen, a pen or a keyboard
//! answers it.
//!
//! Every program of the same user may send this window messages, move it, or press keys and buttons in
//! the person's name. So a click counts only if Windows says that a device made it, if it began and
//! ended here, and if the window has stood uncovered where it was put for a while. It never takes the
//! focus by itself, as the person may be typing: `keys` tells how they bring it here. What a screen reader
//! sees of it is in `voice`, and nothing there answers.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::UiaRootObjectId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VIRTUAL_KEY, VK_SHIFT};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

use crate::turn::Turn;

mod keys;
mod plan;
mod voice;
pub use keys::Combination;
use keys::{Called, Stroke};
pub use plan::Offer;
use plan::{Asking, NOT_YET, inside, plan};
use voice::Shown;

/// What became of a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pressed {
    /// Allow, or Allow once.
    Allow,
    /// Allow until it closes.
    UntilClosed,
    /// Don't allow.
    Dont,
    /// Neither, until it was over.
    Nothing,
    /// The window couldn't be shown.
    Unseen,
}

/// How often it looks whether it is over.
const LOOK: u32 = 30;
/// Screen readers hear nothing of a window that has only just come up.
const HEARD: Duration = Duration::from_millis(300);
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_BORDER.0);
const EXTRA: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0);

thread_local! {
    /// Not kept with the window, where another program could change it.
    static ASKING: RefCell<Option<Asking>> = const { RefCell::new(None) };
    static SHOWN: RefCell<Option<Arc<Shown>>> = const { RefCell::new(None) };
    /// The window that was in front last, which gets the focus back.
    static THEIRS: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

/// Whether the person has come to the question with the keyboard.
static REACHED: AtomicBool = AtomicBool::new(false);

/// Whether the person has the question's focus. Who listens to it instead of reading needs more time.
pub fn reached() -> bool {
    REACHED.load(Ordering::SeqCst)
}

fn shown() -> Option<Arc<Shown>> {
    SHOWN.with(|s| s.try_borrow().ok().and_then(|s| s.clone()))
}

fn with<T>(f: impl FnOnce(&mut Asking) -> T) -> Option<T> {
    // Some calls below make the system call back in here. Those find it taken and change nothing.
    ASKING.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

/// Whether the message being handled was made by the person's hand. Messages that were posted, and input
/// that a program made, say something else.
fn by_hand(devices: &[INPUT_MESSAGE_DEVICE_TYPE]) -> bool {
    let mut source = INPUT_MESSAGE_SOURCE::default();
    // SAFETY: writes to a structure of ours.
    let known = unsafe { GetCurrentInputMessageSource(&mut source) }.is_ok();
    known && counts(source, devices)
}

const POINTERS: [INPUT_MESSAGE_DEVICE_TYPE; 3] = [IMDT_MOUSE, IMDT_TOUCH, IMDT_PEN];

fn counts(source: INPUT_MESSAGE_SOURCE, devices: &[INPUT_MESSAGE_DEVICE_TYPE]) -> bool {
    source.originId == IMO_HARDWARE && devices.contains(&source.deviceType)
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
    // SAFETY: takes nothing.
    let front = unsafe { GetForegroundWindow() };
    if front != window {
        THEIRS.set(front);
    } else if with(|a| a.keys.uncalled()) == Some(true) {
        give_back(window);
    }
    if changed == Some(true) {
        // SAFETY: takes a handle.
        let _ = unsafe { InvalidateRect(Some(window), None, true) };
    }
}

/// The focus goes back where it was, if it is here.
fn give_back(window: HWND) {
    let theirs = THEIRS.get();
    // SAFETY: takes handles; one that is gone is refused.
    unsafe {
        if GetForegroundWindow() == window && !theirs.is_invalid() {
            let _ = SetForegroundWindow(theirs);
        }
    }
}

/// The keys that lead here were pressed.
fn called(window: HWND) {
    with(|a| a.keys.call());
    // SAFETY: takes a handle. Whoever was sent the keys may come forward.
    unsafe {
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(window));
    }
}

/// The focus came or went.
fn focus(window: HWND, here: bool) {
    with(|a| a.keys.focus(here));
    if let Some(shown) = shown() {
        shown.focus(here.then_some(0));
    }
    // SAFETY: takes a handle.
    let _ = unsafe { InvalidateRect(Some(window), None, true) };
}

fn key(window: HWND, down: bool, w: WPARAM, l: LPARAM) {
    let hand = by_hand(&[IMDT_KEYBOARD]);
    let Some(place) = with(|a| a.place) else { return };
    let good = hand && stands(window, &place);
    // SAFETY: takes a number.
    let shift = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;
    let stroke = Stroke { key: VIRTUAL_KEY(w.0 as u16), down, held: l.0 >> 30 & 1 == 1, shift };
    let Some((moved, on, theirs)) = with(|a| (a.stroke(stroke, good), a.keys.on, a.keys.theirs)) else {
        return;
    };
    if theirs {
        REACHED.store(true, Ordering::SeqCst);
    }
    if moved {
        if let Some(shown) = shown() {
            shown.focus(Some(on));
        }
        // SAFETY: takes a handle.
        let _ = unsafe { InvalidateRect(Some(window), None, true) };
    }
}

fn button(window: HWND, down: bool, at: LPARAM) {
    let hand = by_hand(&POINTERS);
    let Some(place) = with(|a| a.place) else { return };
    let good = hand && stands(window, &place);
    let (x, y) = (i32::from(at.0 as i16), i32::from((at.0 >> 16) as i16));
    with(|a| a.press(down, (x, y), good));
}

fn paint(window: HWND) {
    let mut p = PAINTSTRUCT::default();
    // SAFETY: draws on what the system gives out for this, and gives it back.
    unsafe {
        let dc = BeginPaint(window, &mut p);
        with(|a| a.paint(dc));
        let _ = EndPaint(window, &p);
    }
}

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let placed = || with(|_| ()).is_some();
    match message {
        WM_PAINT => paint(h),
        WM_TIMER => look(h),
        WM_LBUTTONDOWN => button(h, true, l),
        WM_LBUTTONUP => button(h, false, l),
        WM_KEYDOWN | WM_SYSKEYDOWN => key(h, true, w, l),
        WM_KEYUP | WM_SYSKEYUP => key(h, false, w, l),
        WM_SETFOCUS => focus(h, true),
        WM_KILLFOCUS => focus(h, false),
        WM_GETOBJECT if l.0 as i32 == UiaRootObjectId => {
            if let Some(shown) = shown() {
                return shown.give(h, w, l);
            }
        }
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

/// Asks the person, and waits until they have answered or `over` is true. One question at a time. `keys`
/// are those the person chose to get to it without a mouse, if they did.
pub fn confirm(
    heading: &str,
    words: &str,
    offer: Offer,
    keys: Option<&Combination>,
    over: &dyn Fn() -> bool,
) -> Pressed {
    let Some(_turn) = Turn::take(over) else { return Pressed::Nothing };
    let keys = Called::new(keys);
    let (mut words, mut news) = (words.to_owned(), format!("An agent has a question. {heading}"));
    if let Some(Called(keys)) = &keys {
        words += &format!("\nWithout a mouse: {}, then Tab and Space.", keys.name());
        news += &format!(" Press {} to go to it.", keys.name());
    }
    let asking = plan(heading, &words, offer, keys.as_ref().map(Called::last));
    let (r, fonts) = (asking.place, asking.fonts);
    // The whole question is the window's name, which is what a screen reader reads out.
    let name = HSTRING::from(format!("{heading}\n{}", asking.words));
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
            let buttons = asking.buttons.iter().map(|(b, name, _)| (inside(*b, &r), *name)).collect();
            let shown = Shown::new(window, &name.to_string(), buttons);
            SHOWN.set(Some(Arc::clone(&shown)));
            THEIRS.set(GetForegroundWindow());
            ASKING.set(Some(asking));
            let _ = MessageBeep(MB_ICONWARNING);
            let answer = wait(window, &news, over);
            give_back(window);
            ASKING.set(None);
            SHOWN.set(None);
            REACHED.store(false, Ordering::SeqCst);
            let _ = DestroyWindow(window);
            answer
        });
        let _ = (DeleteObject(fonts.0.into()), DeleteObject(fonts.1.into()));
        answer
    }
}

fn wait(window: HWND, news: &str, over: &dyn Fn() -> bool) -> Pressed {
    let (mut m, began, mut told) = (MSG::default(), Instant::now(), false);
    // SAFETY: the message lives here, and the window is this thread's.
    unsafe {
        if SetTimer(Some(window), 1, LOOK, None) == 0 {
            return Pressed::Unseen;
        }
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_HOTKEY && Called::is(m.wParam.0) {
                called(window);
            }
            DispatchMessageW(&m);
            if !told && began.elapsed() > HEARD {
                told = true;
                if let Some(shown) = shown() {
                    shown.say(news, true);
                }
            }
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
        let from = |device, origin, all: &[_]| {
            counts(INPUT_MESSAGE_SOURCE { deviceType: device, originId: origin }, all)
        };
        let keys = &[IMDT_KEYBOARD];
        assert!(from(IMDT_MOUSE, IMO_HARDWARE, &POINTERS) && from(IMDT_TOUCH, IMO_HARDWARE, &POINTERS));
        assert!(from(IMDT_KEYBOARD, IMO_HARDWARE, keys));
        // Made by a program, by Windows, or posted.
        for origin in [IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE] {
            assert!(!from(IMDT_MOUSE, origin, &POINTERS) && !from(IMDT_TOUCH, origin, &POINTERS));
            assert!(!from(IMDT_KEYBOARD, origin, keys));
        }
        // Each only for what it is.
        assert!(!from(IMDT_KEYBOARD, IMO_HARDWARE, &POINTERS) && !from(IMDT_MOUSE, IMO_HARDWARE, keys));
        assert!(!from(IMDT_UNAVAILABLE, IMO_HARDWARE, keys));
        assert!(!by_hand(&POINTERS) && !by_hand(keys), "no message at all");
    }
}
