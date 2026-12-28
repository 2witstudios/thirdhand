//! Made-up fingers on a window, for the test that no program answers for the person.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::person::{run_of, what};

/// The window of another program that lies over ours at this place. A list of our own may.
fn over(h: HWND, (x, y): (i32, i32)) -> Option<HWND> {
    // SAFETY: takes numbers and handles; no window gives an empty one.
    let there = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
    (run_of(there) != run_of(h)).then_some(there)
}

/// Stops the test if a click or a finger at this place would go to another program.
#[track_caller]
pub(crate) fn is_ours(h: HWND, at: (i32, i32)) {
    let other = over(h, at);
    assert!(other.is_none(), "over the window at {at:?} lies {}", other.map_or_else(String::new, what));
}

/// Waits until all of the window can be seen: what was put away takes a moment to go.
#[track_caller]
pub(crate) fn lies_open(h: HWND) {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && crate::points(h, 24).into_iter().any(|p| over(h, p).is_some()) {
        crate::pause(20);
    }
    crate::points(h, 24).into_iter().for_each(|p| is_ours(h, p));
}

/// Counts the fingers that Windows took. A round without any shows nothing.
pub(crate) fn touch(h: HWND) {
    // SAFETY: takes numbers.
    unsafe { InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) }.unwrap();
    let down = POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
    let touch = POINTER_INFO { pointerType: PT_TOUCH, pointerFlags: down, ..Default::default() };
    let mut refused = BTreeSet::new();
    lies_open(h);
    let judged = (0..3).any(|_| {
        let (mut taken, mut finger) = (0, POINTER_TOUCH_INFO::default());
        for (x, y) in crate::points(h, 24) {
            is_ours(h, (x, y));
            finger.pointerInfo = POINTER_INFO { ptPixelLocation: POINT { x, y }, ..touch };
            // SAFETY: passed with its length.
            unsafe {
                match InjectTouchInput(&[finger]) {
                    Ok(()) => taken += 1,
                    Err(e) => drop(refused.insert(e.to_string())),
                }
                crate::pause(12);
                finger.pointerInfo.pointerFlags = POINTER_FLAG_UP;
                let _ = InjectTouchInput(&[finger]);
            }
            crate::pause(12);
        }
        taken > 0
    });
    println!("fingers that Windows refused: {refused:?}");
    assert!(judged, "Windows took no finger, three times over, so this test would prove nothing");
}
