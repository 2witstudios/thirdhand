//! Where the window stands, and whether the person can see all of it.

use std::ptr::NonNull;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSPanel, NSScreen};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGFloat};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::*;

use super::inside;
use crate::clock;

/// Whether another window lies over any of it. Not the pointer, which is a window too.
pub(super) fn covered(panel: &NSPanel) -> bool {
    let Ok(number) = u32::try_from(panel.windowNumber()) else { return true };
    let above = CGWindowListOption::OptionOnScreenAboveWindow;
    // It can't be known, so it can't be trusted.
    let Some(all) = CGWindowListCopyWindowInfo(above, number) else { return true };
    let own = panel.frame();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().any(|w| {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64));
        // SAFETY: names that the system defines and never changes.
        let (alpha, layer, bounds) =
            unsafe { (number(kCGWindowAlpha), number(kCGWindowLayer), w.get(kCGWindowBounds)) };
        let pointer = f64::from(CGWindowLevelForKey(CGWindowLevelKey::CursorWindowLevelKey));
        if alpha == Some(0.0) || layer == Some(pointer) {
            return false;
        }
        let mut r = CGRect::default();
        let bounds = bounds.as_ref().and_then(|b| b.downcast_ref::<CFDictionary>());
        // SAFETY: the dictionary is one the system made for this call, and the place is ours.
        let known = unsafe { CGRectMakeWithDictionaryRepresentation(bounds, NonNull::from(&mut r).as_ptr()) };
        let covers = !known || meets(&r, &from_top(own));
        if covers {
            clock::trace(&format!("question: a window lies over it, at level {layer:?}"));
        }
        covers
    })
}

fn meets(a: &CGRect, b: &CGRect) -> bool {
    let apart = |a: CGFloat, long: CGFloat, b: CGFloat, wide: CGFloat| a + long <= b || b + wide <= a;
    !apart(a.origin.x, a.size.width, b.origin.x, b.size.width)
        && !apart(a.origin.y, a.size.height, b.origin.y, b.size.height)
}

/// AppKit counts from the bottom of the first screen, the window server from its top.
fn from_top(mut r: CGRect) -> CGRect {
    let high = CGDisplayBounds(CGMainDisplayID()).size.height;
    r.origin.y = high - r.origin.y - r.size.height;
    r
}

/// Where a window of this size goes: a little above the middle of the screen that has the keyboard.
pub(super) fn place(main: MainThreadMarker, size: CGSize) -> CGRect {
    let screen = NSScreen::mainScreen(main).map(|s| s.visibleFrame()).unwrap_or_default();
    let left = screen.origin.x + (screen.size.width - size.width) / 2.0;
    let bottom = screen.origin.y + (screen.size.height - size.height).max(0.0) * 0.7;
    CGRect::new(CGPoint::new(left.round(), bottom.round()), size)
}

/// Whether all of it is on one of the screens there are now.
pub(super) fn on_a_screen(main: MainThreadMarker, r: &CGRect) -> bool {
    let end = CGPoint::new(r.origin.x + r.size.width - 1.0, r.origin.y + r.size.height - 1.0);
    NSScreen::screens(main).to_vec().iter().any(|s| inside(&s.frame(), r.origin) && inside(&s.frame(), end))
}
