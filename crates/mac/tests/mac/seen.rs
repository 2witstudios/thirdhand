//! Where an app can be seen, for a click of the person's.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect};
use objc2_core_graphics::{
    CGDisplayBounds, CGMainDisplayID, CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo,
    CGWindowListOption, kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
};

/// The windows on the screen in the usual layer, front to back: whose each is, and where.
fn windows() -> Option<Vec<(u32, CGRect)>> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (layer, owner, bounds) = unsafe { (kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds) };
    let windows = all.iter().filter_map(|w| {
        let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        let mut at = CGRect::default();
        let found = w.get(bounds)?;
        // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
        let known = unsafe { CGRectMakeWithDictionaryRepresentation(found.downcast_ref(), &raw mut at) };
        (known && number(layer)? == 0).then_some((number(owner)? as u32, at))
    });
    Some(windows.collect())
}

/// Prints where each window is, for a page that is told to be covered.
pub(crate) fn lies(run: i32) {
    println!("       the display: {:?}", CGDisplayBounds(CGMainDisplayID()));
    for (of, at) in windows().unwrap_or_default() {
        let its = if i64::from(of) == i64::from(run) { ", the browser's" } else { "" };
        println!("       front to back, a window of {of}{its}: {at:?}");
    }
}

/// A place on the screen where a window of this app is on top, but not where one of the others has its window.
pub(crate) fn seen_of(pid: u32, others: &[u32]) -> Option<CGPoint> {
    let windows = windows()?;
    let holds = |r: &CGRect, p: &CGPoint| {
        let (x, y) = (p.x - r.origin.x, p.y - r.origin.y);
        x > 4.0 && y > 4.0 && x < r.size.width - 4.0 && y < r.size.height - 4.0
    };
    // From above the Dock up to below the menu bar, however high the screen is.
    let lowest = CGDisplayBounds(CGMainDisplayID()).size.height - 68.0;
    let rows = (0..).map(|y| lowest - f64::from(y) * 15.0).take_while(|y| *y > 100.0);
    let mut places = rows.flat_map(|y| (0..60).map(move |x| CGPoint::new(f64::from(x) * 20.0, y)));
    places.find(|p| {
        windows.iter().find(|(_, r)| holds(r, p)).is_some_and(|w| w.0 == pid)
            && !windows.iter().any(|(of, r)| others.contains(of) && holds(r, p))
    })
}
