//! The windows on the screen, as the window server has them. No app is asked.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect};
use objc2_core_graphics::*;

/// A window that is on the screen. What isn't known of it is -1.
pub(crate) struct Shown {
    pub(crate) id: i64,
    /// The process whose it is.
    pub(crate) pid: i32,
    pub(crate) level: i64,
    /// Whether anything of it can be seen.
    pub(crate) seen: bool,
    /// Where it is, if that is known.
    pub(crate) at: Option<CGRect>,
}

/// All of them, the front one first. Nothing if it can't be known.
pub(crate) fn shown() -> Option<Vec<Shown>> {
    list(CGWindowListOption::OptionOnScreenOnly, 0)
}

/// Those over the one with this number.
pub(crate) fn above(number: u32) -> Option<Vec<Shown>> {
    list(CGWindowListOption::OptionOnScreenAboveWindow, number)
}

fn list(which: CGWindowListOption, number: u32) -> Option<Vec<Shown>> {
    let all = CGWindowListCopyWindowInfo(which, number)?;
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (id, owner, layer, alpha, bounds) =
        unsafe { (kCGWindowNumber, kCGWindowOwnerPID, kCGWindowLayer, kCGWindowAlpha, kCGWindowBounds) };
    let about = |w: CFRetained<CFDictionary<CFString, CFType>>| {
        let number = |key| w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64));
        let whole = |key| number(key).map_or(-1, |n| n as i64);
        let (place, mut at) = (w.get(bounds), CGRect::default());
        let place = place.as_ref().and_then(|b| b.downcast_ref());
        // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
        let known = unsafe { CGRectMakeWithDictionaryRepresentation(place, &raw mut at) };
        Shown {
            id: whole(id),
            pid: i32::try_from(whole(owner)).unwrap_or(-1),
            level: whole(layer),
            seen: number(alpha) != Some(0.0),
            at: known.then_some(at),
        }
    };
    Some(all.iter().map(about).collect())
}

/// The level of the pointer, which is a window too.
pub(crate) fn pointers_level() -> i64 {
    CGWindowLevelForKey(CGWindowLevelKey::CursorWindowLevelKey).into()
}

/// AppKit counts from the bottom of the first screen, the window server from its top.
pub(crate) fn from_top(mut r: CGRect) -> CGRect {
    r.origin.y = CGDisplayBounds(CGMainDisplayID()).size.height - r.origin.y - r.size.height;
    r
}

pub(crate) fn inside(r: &CGRect, at: CGPoint) -> bool {
    let (x, y) = (at.x - r.origin.x, at.y - r.origin.y);
    x >= 0.0 && y >= 0.0 && x < r.size.width && y < r.size.height
}
