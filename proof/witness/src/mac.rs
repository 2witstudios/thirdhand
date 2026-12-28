use super::{KEYS, Lying, Mouse};
use core_foundation::{
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    number::CFNumber,
    string::{CFString, CFStringRef},
};
use core_graphics::{
    event::{CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton},
    event_source::{CGEventSource, CGEventSourceStateID},
    geometry::{CGPoint, CGRect},
    window::{copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowListOptionOnScreenOnly, kCGWindowOwnerName, kCGWindowOwnerPID},
};
use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardTypeString, NSRunningApplication};
use objc2_foundation::{MainThreadMarker, NSString};

const COMMAND: u16 = 55;
/// The level macOS draws open menus at.
const MENU_LEVEL: i32 = 101;

#[repr(C)]
#[derive(Default)]
struct ProcessSerialNumber {
    high: u32,
    low: u32,
}
// Deprecated, and the only public way to ask that is right at once in a process without a main run loop.
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn GetFrontProcess(psn: *mut ProcessSerialNumber) -> i16;
    fn GetProcessPID(psn: *const ProcessSerialNumber, pid: *mut i32) -> i32;
    fn CGPreflightPostEventAccess() -> bool;
}

unsafe extern "C" {
    fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
}

/// This thread goes before others when the machine is busy.
pub fn first_in_line() {
    const USER_INTERACTIVE: u32 = 0x21;
    // SAFETY: only this thread's own class changes. Refused, it stays as it was.
    unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
}

/// Whether macOS lets this process send keys and clicks. Without that they are lost, and nobody is told.
pub fn may_send() -> bool {
    // SAFETY: it takes nothing and only looks.
    unsafe { CGPreflightPostEventAccess() }
}

fn source() -> Option<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok()
}

/// Presses and releases a key, with Command if asked.
pub fn key(c: char, command: bool) {
    let code = KEYS.iter().find(|k| k.0 == c).map_or(49, |k| k.2);
    let post = |code, down, flags| {
        if let Some(e) = source().and_then(|s| CGEvent::new_keyboard_event(s, code, down).ok()) {
            e.set_flags(flags);
            e.post(CGEventTapLocation::HID);
        }
    };
    let held = if command { CGEventFlags::CGEventFlagCommand } else { CGEventFlags::empty() };
    if command {
        post(COMMAND, true, held);
    }
    post(code, true, held);
    post(code, false, held);
    if command {
        post(COMMAND, false, CGEventFlags::empty());
    }
}

pub fn mouse(what: Mouse, x: i32, y: i32) {
    let kind = match what {
        Mouse::Move => CGEventType::MouseMoved,
        Mouse::Down => CGEventType::LeftMouseDown,
        Mouse::Drag => CGEventType::LeftMouseDragged,
        Mouse::Up => CGEventType::LeftMouseUp,
    };
    if let Some(e) = source().and_then(|s| CGEvent::new_mouse_event(s, kind, CGPoint::new(x.into(), y.into()), CGMouseButton::Left).ok()) {
        e.post(CGEventTapLocation::HID);
    }
}

pub fn pointer() -> (i32, i32) {
    source().and_then(|s| CGEvent::new(s).ok()).map_or((0, 0), |e| (e.location().x.round() as i32, e.location().y.round() as i32))
}

/// The process in front.
pub fn front() -> u32 {
    let (mut psn, mut pid) = (ProcessSerialNumber::default(), 0);
    // SAFETY: both only write to the two values passed.
    unsafe {
        if GetFrontProcess(&mut psn) == 0 {
            GetProcessPID(&psn, &mut pid);
        }
    }
    pid.cast_unsigned()
}

pub fn name(pid: u32) -> String {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid.cast_signed()).and_then(|a| a.localizedName()).map_or_else(|| format!("process {pid}"), |n| n.to_string())
}

pub fn windows(ours: [u32; 2]) -> Lying {
    type Window = CFDictionary<CFString, CFType>;
    let get = |w: &Window, key: CFStringRef| {
        // SAFETY: the keys are constants of the system.
        let key = unsafe { CFString::wrap_under_get_rule(key) };
        w.find(&key).map(|v| (*v).clone())
    };
    let number = |w: &Window, key| get(w, key)?.downcast::<CFNumber>()?.to_i32();
    // SAFETY: a constant of the system.
    let owner = |w: &Window| get(w, unsafe { kCGWindowOwnerName }).and_then(|o| o.downcast::<CFString>()).map_or_else(|| "an app".into(), |o| o.to_string());
    // SAFETY: a constant of the system.
    let area = |w: &Window| CGRect::from_dict_representation(&get(w, unsafe { kCGWindowBounds })?.downcast::<CFDictionary>()?);
    let mut all = Lying::default();
    let mut above: Vec<(CGRect, String)> = Vec::new();
    // Front to back.
    for w in copy_window_info(kCGWindowListOptionOnScreenOnly, kCGNullWindowID).iter().flat_map(|all| all.iter()) {
        // SAFETY: the list holds dictionaries with string keys.
        let w = unsafe { Window::wrap_under_get_rule(w.cast()) };
        // SAFETY: constants of the system.
        let (level, pid) = unsafe { (number(&w, kCGWindowLayer), number(&w, kCGWindowOwnerPID)) };
        match (level, area(&w)) {
            (Some(MENU_LEVEL), _) => all.menu = all.menu.or_else(|| Some(owner(&w))),
            (Some(0), Some(area)) if pid.is_some_and(|p| ours.contains(&p.cast_unsigned())) => {
                all.own.push((pid.unwrap_or_default().cast_unsigned(), area.origin.y as i32));
                all.cover = all.cover.or_else(|| above.iter().find(|(a, _)| a.is_intersects(&area)).map(|(_, by)| by.clone()));
            }
            (Some(0), Some(area)) => above.push((area, owner(&w))),
            _ => {}
        }
    }
    all
}

/// Puts this process's windows on top, without taking the front. macOS opens a new app's window beneath the app in front at times.
/// Only those that show: AppKit keeps hidden ones of its own on the list, and this would bring them out.
pub fn raise() {
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main).windows().iter().filter(|w| w.isVisible()).for_each(|w| w.orderFrontRegardless());
    }
}

pub fn clipboard_changes() -> i64 {
    NSPasteboard::generalPasteboard().changeCount() as i64
}

pub fn copy(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: a constant of the system.
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}

pub fn paste() -> String {
    // SAFETY: a constant of the system.
    NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString }).map_or_else(String::new, |s| s.to_string())
}
