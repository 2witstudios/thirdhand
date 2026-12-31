//! What the person has in their hands: which devices tell us each time something is done with them.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_INPUTSINK, RegisterRawInputDevices};

/// The page of a mouse and a keyboard in the numbers that all such devices have, and that of what is touched.
const DESKTOP: u16 = 1;
const TOUCHED: u16 = 0x0D;

/// Each is told to this window from now on, whatever is in front.
pub(crate) fn listen(window: HWND) {
    let device = |(page, usage)| RAWINPUTDEVICE {
        usUsagePage: page,
        usUsage: usage,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: window,
    };
    // 6 is a keyboard, 2 a mouse. Then a tablet, a pen and a screen: a touchpad is a mouse as well. By themselves, so
    // that a computer that refuses these still tells the others.
    for these in [&[(DESKTOP, 6), (DESKTOP, 2)][..], &[(TOUCHED, 1), (TOUCHED, 2), (TOUCHED, 4)]] {
        let all: Vec<_> = these.iter().copied().map(device).collect();
        // SAFETY: the devices are passed with their size, and the window is ours.
        let _ = unsafe { RegisterRawInputDevices(&all, size_of::<RAWINPUTDEVICE>() as u32) };
    }
}
