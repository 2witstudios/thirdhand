//! Where the window stands, whether the person can see all of it, and whether it is them who does something there.

use std::ptr::NonNull;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSPanel, NSScreen};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGFloat};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::*;

use super::inside;
use crate::clock;

/// Whether the person did this with a device of their own. macOS notes with each event which program made it,
/// whatever that program writes there itself, and none for a device.
pub(super) fn by_hand(event: &NSEvent) -> bool {
    event
        .CGEvent()
        .is_some_and(|e| CGEvent::integer_value_field(Some(&e), CGEventField::EventSourceUnixProcessID) == 0)
}

/// Whether another window lies over any of it, whoever's it is and whether or not clicks go through it. Not the pointer,
/// which is a window too: the window server's own. Any program can put one at the same level.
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
        let (alpha, layer, owner, bounds) = unsafe {
            (
                number(kCGWindowAlpha),
                number(kCGWindowLayer),
                number(kCGWindowOwnerPID),
                w.get(kCGWindowBounds),
            )
        };
        let pointer = f64::from(CGWindowLevelForKey(CGWindowLevelKey::CursorWindowLevelKey));
        if alpha == Some(0.0) || layer == Some(pointer) && owner.is_some_and(is_window_server) {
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

/// Whether this process is macOS's window server, by the program it runs and not by a name that it gives itself.
#[expect(clippy::cast_possible_truncation, reason = "a process number that came as a number of another kind")]
fn is_window_server(pid: f64) -> bool {
    unsafe extern "C" {
        fn proc_pidpath(pid: i32, to: *mut u8, size: u32) -> i32;
    }
    const PROGRAM: &str =
        "/System/Library/PrivateFrameworks/SkyLight.framework/Versions/A/Resources/WindowServer";
    // `PROC_PIDPATHINFO_MAXSIZE` in `libproc.h`.
    let mut path = [0; 4096];
    // SAFETY: the place is ours and as large as is said.
    let long = unsafe { proc_pidpath(pid as i32, path.as_mut_ptr(), 4096) };
    usize::try_from(long).is_ok_and(|long| path.get(..long) == Some(PROGRAM.as_bytes()))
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

/// Where a window of this size goes: a little above the middle of the screen that has the keyboard, and beside the pointer
/// if that is there. Someone may be about to click.
pub(super) fn place(main: MainThreadMarker, size: CGSize) -> CGRect {
    let screen = NSScreen::mainScreen(main).map(|s| s.visibleFrame()).unwrap_or_default();
    let left = screen.origin.x + (screen.size.width - size.width) / 2.0;
    let bottom = screen.origin.y + (screen.size.height - size.height).max(0.0) * 0.7;
    let middle = CGRect::new(CGPoint::new(left.round(), bottom.round()), size);
    beside(NSEvent::mouseLocation(), middle, &screen)
}

/// This place, or the nearest on the same screen that keeps away from the pointer. The place itself if there is none.
fn beside(pointer: CGPoint, r: CGRect, screen: &CGRect) -> CGRect {
    const AWAY: CGFloat = 20.0;
    let near = |r: &CGRect| {
        let from = CGPoint::new(r.origin.x - AWAY, r.origin.y - AWAY);
        inside(
            &CGRect::new(from, CGSize::new(r.size.width + 2.0 * AWAY, r.size.height + 2.0 * AWAY)),
            pointer,
        )
    };
    if !near(&r) {
        return r;
    }
    let (wide, high) = (r.size.width, r.size.height);
    let fits = |r: &CGRect| {
        r.origin.x >= screen.origin.x
            && r.origin.y >= screen.origin.y
            && r.origin.x + wide <= screen.origin.x + screen.size.width
            && r.origin.y + high <= screen.origin.y + screen.size.height
    };
    let far = |to: &CGRect| (to.origin.x - r.origin.x).abs() + (to.origin.y - r.origin.y).abs();
    let places = [
        CGPoint::new(r.origin.x, (pointer.y + AWAY + 1.0).ceil()),
        CGPoint::new(r.origin.x, (pointer.y - AWAY - high - 1.0).floor()),
        CGPoint::new((pointer.x + AWAY + 1.0).ceil(), r.origin.y),
        CGPoint::new((pointer.x - AWAY - wide - 1.0).floor(), r.origin.y),
    ];
    let places = places.into_iter().map(|at| CGRect::new(at, r.size)).filter(fits);
    places.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(r)
}

/// Whether all of it is on one of the screens there are now.
pub(super) fn on_a_screen(main: MainThreadMarker, r: &CGRect) -> bool {
    let end = CGPoint::new(r.origin.x + r.size.width - 1.0, r.origin.y + r.size.height - 1.0);
    NSScreen::screens(main).to_vec().iter().any(|s| inside(&s.frame(), r.origin) && inside(&s.frame(), end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_comes_up_under_the_pointer() {
        let screen = CGRect::new(CGPoint::ZERO, CGSize::new(1024.0, 700.0));
        let middle = CGRect::new(CGPoint::new(272.0, 350.0), CGSize::new(480.0, 200.0));
        for (x, y) in (0..1024u16).step_by(8).flat_map(|x| (0..700u16).step_by(7).map(move |y| (x, y))) {
            let pointer = CGPoint::new(x.into(), y.into());
            let r = beside(pointer, middle, &screen);
            assert!(!inside(&r, pointer), "{x}, {y}: {r:?}");
            assert!(meets(&r, &screen) && r.origin.x >= 0.0 && r.origin.y >= 0.0, "{r:?}");
            assert!(r.origin.x + 480.0 <= 1024.0 && r.origin.y + 200.0 <= 700.0, "{r:?}");
        }
        assert_eq!(beside(CGPoint::new(10.0, 10.0), middle, &screen), middle);
    }
}
