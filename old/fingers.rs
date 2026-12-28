//! Made-up fingers on a window, for the test that no program answers for the person.

use std::collections::BTreeSet;

use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Counts the fingers that Windows took and that lay on our window. A round without any shows nothing.
pub(crate) fn touch(h: HWND) {
    // SAFETY: takes numbers.
    unsafe { InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) }.unwrap();
    let down = POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
    let touch = POINTER_INFO { pointerType: PT_TOUCH, pointerFlags: down, ..Default::default() };
    let mut in_the_way = BTreeSet::new();
    let judged = (0..3).any(|_| {
        let (mut ours, mut finger) = (0, POINTER_TOUCH_INFO::default());
        for (x, y) in crate::points(h, 24) {
            finger.pointerInfo = POINTER_INFO { ptPixelLocation: POINT { x, y }, ..touch };
            // SAFETY: passed with its length.
            unsafe {
                let over = Some(GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT)).filter(|w| *w != h);
                match (InjectTouchInput(&[finger]), over.map(crate::person::what)) {
                    (Ok(()), None) => ours += 1,
                    missed => drop(in_the_way.insert(format!("{missed:?}"))),
                }
                crate::pause(12);
                finger.pointerInfo.pointerFlags = POINTER_FLAG_UP;
                let _ = InjectTouchInput(&[finger]);
            }
            crate::pause(12);
        }
        ours > 0
    });
    println!("fingers that were refused, or came to another window: {in_the_way:#?}");
    assert!(judged, "no finger came to the window, three times over, so this test would prove nothing");
}
