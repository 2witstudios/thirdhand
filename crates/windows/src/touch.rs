//! What the person's hands do, as raw input tells it: that a key or a button was pressed, that the pointer moved,
//! and nothing about which key, except for those that change windows. Raw input also tells of a button that a hook
//! has held back, and whose it was: so what we send never counts as theirs.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RAWKEYBOARD, RAWMOUSE, RID_INPUT,
    RIDEV_INPUTSINK, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_MESSAGE, RI_KEY_BREAK, RegisterClassW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_INPUT, WNDCLASSW,
};
use windows::core::w;

use crate::ears::tick;
use crate::{clicks, desk, held};

/// Marks what is sent from here, so it doesn't count as the person's.
pub(crate) const OURS: usize = 0x3368_6E64;

/// When their hands last did anything, moving the pointer and scrolling too, in the system's milliseconds.
static STIRRED: AtomicU64 = AtomicU64::new(0);
/// When they last pressed a key or a button.
static TOUCHED: AtomicU64 = AtomicU64::new(0);
/// When they last clicked, or pressed a key that can bring an app forward.
static SWITCHED: AtomicU64 = AtomicU64::new(0);
/// The app they last clicked in, unless they have pressed a key since.
static CLICKED: AtomicU32 = AtomicU32::new(0);
/// Whether the last key they pressed was Escape, which leaves a list of windows without a choice.
static ESCAPED: AtomicBool = AtomicBool::new(false);
/// When each button last came up. 0 while their finger is on it.
static LET_GO: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// Left, right, middle and the two at the side go down with these bits, and up with the next one each.
const DOWN: u32 = 0x155;

/// Before we listened, the system's own note has to do. It counts the pointer's moves too.
pub(crate) fn begin() {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: the structure says its own size.
    let known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
    let now = tick();
    let last = if known { now - u64::from((now as u32).wrapping_sub(last.dwTime)) } else { now };
    TOUCHED.store(last, SeqCst);
    STIRRED.store(last, SeqCst);
}

/// Asks the system for what keyboards and mice do. For the thread that takes the messages.
pub(crate) fn listen() {
    // SAFETY: the class and its name live as long as the program, and the window belongs to this thread.
    let window = unsafe {
        let class =
            WNDCLASSW { lpfnWndProc: Some(heard), lpszClassName: w!("thirdhand ears"), ..Default::default() };
        RegisterClassW(&class);
        let (ex, style, parent) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0), Some(HWND_MESSAGE));
        CreateWindowExW(ex, class.lpszClassName, None, style, 0, 0, 0, 0, parent, None, None, None)
    };
    let Ok(window) = window else { return };
    // 6 is a keyboard, 2 a mouse.
    let device = |usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: window,
    };
    // SAFETY: the devices are passed with their size, and the window is ours.
    let _ = unsafe { RegisterRawInputDevices(&[6, 2].map(device), size_of::<RAWINPUTDEVICE>() as u32) };
}

fn since(when: &AtomicU64) -> Duration {
    Duration::from_millis(tick().saturating_sub(when.load(SeqCst)))
}

/// How long their hands have been still. Not at all while they hold a button, or a key that would change ours.
pub(crate) fn idle() -> Duration {
    // SAFETY: takes a key's number.
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0.into()) } < 0;
    let keys = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN];
    let buttons = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2];
    if keys.into_iter().chain(buttons).any(held) { Duration::ZERO } else { since(&STIRRED) }
}

/// Whether the person used the keyboard or a mouse button after that.
pub(crate) fn touched_since(tick: u64) -> bool {
    TOUCHED.load(SeqCst) > tick
}

/// How long ago the person last touched something, whatever they hold now.
pub(crate) fn since_touched() -> Duration {
    since(&TOUCHED)
}

/// Whether an app got the last of what the person did.
pub(crate) fn clicked_last(pid: u32) -> bool {
    CLICKED.load(SeqCst) == pid
}

/// How long ago the person last did something that can bring an app forward. Neither typing nor moving is that.
pub(crate) fn since_called() -> Duration {
    since(&SWITCHED)
}

/// Whether they left it at that: Escape was the last key.
pub(crate) fn escaped() -> bool {
    ESCAPED.load(SeqCst)
}

/// Whether the person may have chosen a window since then.
pub(crate) fn switched_since(tick: u64) -> bool {
    SWITCHED.load(SeqCst) >= tick
}

/// Whether their finger has left this button since then and not come back, by the bit with which it goes down. The
/// system may think otherwise.
pub(crate) fn let_go_since(button: u32, tick: u64) -> bool {
    LET_GO[button.trailing_zeros() as usize / 2].load(SeqCst) >= tick
}

unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_INPUT {
        let (mut raw, mut size) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
        let (header, into) = (size_of::<RAWINPUTHEADER>() as u32, (&raw mut raw).cast());
        // SAFETY: the buffer is as big as it is said to be, and the handle came with this message.
        let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(into), &mut size, header) };
        if got != u32::MAX && raw.header.dwType == RIM_TYPEKEYBOARD.0 {
            // SAFETY: the type says which of the union it is.
            key(unsafe { &raw.data.keyboard });
        } else if got != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE.0 {
            // SAFETY: as above.
            mouse(unsafe { &raw.data.mouse });
        }
    }
    // SAFETY: passed on as it came.
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn key(key: &RAWKEYBOARD) {
    if key.ExtraInformation as usize == OURS {
        return;
    }
    touched([VK_MENU.0, VK_LWIN.0, VK_RWIN.0].contains(&key.VKey) || desk::in_a_launcher());
    CLICKED.store(0, SeqCst);
    let was = ESCAPED.load(SeqCst) && u32::from(key.Flags) & RI_KEY_BREAK != 0;
    ESCAPED.store(was || key.VKey == VK_ESCAPE.0, SeqCst);
}

fn mouse(mouse: &RAWMOUSE) {
    // SAFETY: both of the union are numbers.
    let buttons = u32::from(unsafe { mouse.Anonymous.Anonymous.usButtonFlags });
    if buttons & DOWN != 0 {
        // Of a click that was held back, ours is the one that arrives.
        CLICKED.store(desk::app_of(clicks::under_the_pointer()), SeqCst);
        ESCAPED.store(false, SeqCst);
    }
    if mouse.ulExtraInformation as usize == OURS {
        return;
    }
    let (down, up) = (buttons & DOWN, buttons >> 1 & DOWN);
    let now = tick();
    for (n, last) in LET_GO.iter().enumerate().filter(|(n, _)| (up | down) >> (2 * n) & 1 != 0) {
        last.store(if down >> (2 * n) & 1 != 0 { 0 } else { now }, SeqCst);
    }
    if down != 0 {
        touched(true);
    }
    // 1 says that this is a place and not a way, as screens and remote desktops tell it.
    if buttons != 0 || mouse.usFlags.0 & 1 != 0 || (mouse.lLastX, mouse.lLastY) != (0, 0) {
        STIRRED.store(now, SeqCst);
    }
}

fn touched(switches: bool) {
    let now = tick();
    STIRRED.store(now, SeqCst);
    TOUCHED.store(now, SeqCst);
    held::let_go();
    if switches {
        SWITCHED.store(now, SeqCst);
    }
}
