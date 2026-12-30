//! A browser's button and windows by macOS's own calls and not thirdhand's, to see what goes wrong without it.

use std::ptr::NonNull;

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint, CGSize};

/// The windows it lists.
fn windows(pid: i32) -> Vec<CFRetained<AXUIElement>> {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(pid) };
    let all = get(&app, "AXWindows").expect("it tells no windows");
    let all = all.downcast::<CFArray>().unwrap();
    // SAFETY: a list of windows, and those in it, kept for longer than the list is.
    let one =
        |n| unsafe { NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p)) };
    (0..all.count()).filter_map(one).collect()
}

/// All its windows, into the Dock or out of it.
pub(crate) fn minimises(pid: i32, to: bool) {
    for window in windows(pid) {
        // SAFETY: takes a yes or no.
        let _ = unsafe {
            window.set_attribute_value(&CFString::from_static_str("AXMinimized"), CFBoolean::new(to))
        };
    }
}

/// Lays the windows of this app like stairs behind the one whose name begins so, and all as narrow: whichever is on top, the upper right
/// corner of each shows. Safari puts a new one right over the last, and a page that nothing can be seen of isn't told (run 52584617311).
/// Only moved to the right, one stuck out past the edge of the screen alone (run 52630946614).
pub(crate) fn apart(pid: i32, name: &str) {
    let mut all = windows(pid);
    all.sort_by_key(|w| !title(w).starts_with(name));
    let mut from = CGPoint::new(0.0, 0.0);
    let first = all.first().filter(|w| title(w).starts_with(name));
    // SAFETY: a point is read into a point, and the kind is checked by the call.
    let read =
        |v: CFRetained<AXValue>| unsafe { v.value(AXValueType::CGPoint, NonNull::from(&mut from).cast()) };
    if !first.and_then(|w| get(w, "AXPosition")?.downcast::<AXValue>().ok()).is_some_and(read) {
        return println!("       no window is called {name:?}, or it doesn't say where it is");
    }
    for (n, window) in (0u8..).zip(&all) {
        let mut at = CGPoint::new(from.x + 80.0 * f64::from(n), from.y + 60.0 * f64::from(n));
        let mut size = CGSize::new(700.0, 500.0);
        // SAFETY: a point is given as a point, and a size as a size.
        let done = unsafe {
            let size = AXValue::new(AXValueType::CGSize, NonNull::from(&mut size).cast()).unwrap();
            let at = AXValue::new(AXValueType::CGPoint, NonNull::from(&mut at).cast()).unwrap();
            [("AXSize", size), ("AXPosition", at)]
                .map(|(what, to)| window.set_attribute_value(&CFString::from_static_str(what), &to))
        };
        println!("       {:?} is laid at {at:?}: {done:?}", title(window));
    }
}

/// Closes every other window of this app, as rows before leave some: one of Safari's with its start page was there when the
/// time in front didn't do for the click (run 52630946614). That it was the cause isn't shown.
pub(crate) fn alone(pid: i32, name: &str) {
    beside(pid, name, 0);
}

/// Closes the other windows of this app but so many. One of Chrome's kept its size on a small display and hid the next one, however they
/// were laid (macOS 15, run 52647684286).
pub(crate) fn beside(pid: i32, name: &str, most: usize) {
    let all = windows(pid);
    if !all.iter().any(|w| title(w).starts_with(name)) {
        return println!("       no window is called {name:?}, so none is closed");
    }
    for window in all.iter().filter(|w| !title(w).starts_with(name)).skip(most) {
        let close = get(window, "AXCloseButton").and_then(|b| b.downcast::<AXUIElement>().ok());
        println!("       {:?} is closed: {}", title(window), close.is_some());
        close.iter().for_each(|close| press(close));
    }
}

/// Gives the window called so the very place and size that another one of this app has, which may not take the one it is given.
pub(crate) fn over(pid: i32, name: &str) {
    let all = windows(pid);
    let (its, others): (Vec<_>, Vec<_>) = all.iter().partition(|w| title(w).starts_with(name));
    let (Some(its), Some(other)) = (its.first(), others.first()) else {
        return println!("       there aren't two windows, one of them called {name:?}");
    };
    // A second time, as the first place can keep it from being as large.
    for what in ["AXPosition", "AXSize", "AXPosition", "AXSize"] {
        let to = get(other, what).expect("it says where it is");
        // SAFETY: what one window says of itself is given to another one.
        let done = unsafe { its.set_attribute_value(&CFString::from_static_str(what), &to) };
        println!("       {:?} gets the {what} of {:?}: {done:?}", title(its), title(other));
    }
}

/// Has a window that isn't called so over the others of this app, so that a letter goes there.
pub(crate) fn raises_another(pid: i32, name: &str) {
    if let Some(window) = windows(pid).iter().find(|w| !title(w).starts_with(name)) {
        // SAFETY: an action that every window has.
        let done = unsafe { window.perform_action(&CFString::from_static_str("AXRaise")) };
        println!("       {:?} is raised: {done:?}", title(window));
    }
}

/// The first of this role with this word in its name.
pub(crate) fn find(pid: i32, role: &str, word: &str) -> Option<CFRetained<AXUIElement>> {
    first(pid, role, |title| title.contains(word))
}

/// The first of this role with this very name: Safari's menus have "Move Tab to New Window" too (run 52584617311).
pub(crate) fn called(pid: i32, role: &str, name: &str) -> Option<CFRetained<AXUIElement>> {
    first(pid, role, |title| title == name)
}

fn first(pid: i32, role: &str, is: impl Fn(&str) -> bool) -> Option<CFRetained<AXUIElement>> {
    // SAFETY: takes any number.
    let mut open = vec![unsafe { AXUIElement::new_application(pid) }];
    while let Some(el) = open.pop() {
        if text(&el, "AXRole").as_deref() == Some(role) && is(&title(&el)) {
            return Some(el);
        }
        let Some(all) = get(&el, "AXChildren").and_then(|v| v.downcast::<CFArray>().ok()) else {
            continue;
        };
        for n in 0..all.count() {
            // SAFETY: a list of elements, and one of those in it, kept for longer than the list is.
            open.extend(unsafe {
                NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p))
            });
        }
    }
    None
}

fn get(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

/// What has the cursor in this app, and the window or sheet that it is in: the role and the name of each, and what macOS calls that one.
pub(crate) fn cursor(pid: i32) -> Option<[String; 4]> {
    let up = |el: &AXUIElement, name| get(el, name)?.downcast::<AXUIElement>().ok();
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(pid) };
    let first = up(&app, "AXFocusedUIElement")?;
    let says = |el: &AXUIElement, name| text(el, name).unwrap_or_default();
    let role = says(&first, "AXRole");
    let mut at = first;
    for _ in 0..80 {
        let now = says(&at, "AXRole");
        if ["AXWindow", "AXSheet"].contains(&&*now) {
            return Some([role, now, title(&at), says(&at, "AXIdentifier")]);
        }
        at = up(&at, "AXParent")?;
    }
    None
}

pub(crate) fn title(el: &AXUIElement) -> String {
    text(el, "AXTitle").or_else(|| text(el, "AXDescription")).unwrap_or_default()
}

fn text(el: &AXUIElement, name: &'static str) -> Option<String> {
    Some(get(el, name)?.downcast_ref::<CFString>()?.to_string()).filter(|t| !t.is_empty())
}

pub(crate) fn press(el: &AXUIElement) {
    // SAFETY: an action that every button and tab has.
    let _ = unsafe { el.perform_action(&CFString::from_static_str("AXPress")) };
}
