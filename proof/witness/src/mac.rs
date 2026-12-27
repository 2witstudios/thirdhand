use super::{KEYS, Mouse};
use core_foundation::{base::TCFType, dictionary::CFDictionary, number::CFNumber, string::CFString};
use core_graphics::{
    event::{CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton},
    event_source::{CGEventSource, CGEventSourceStateID},
    geometry::CGPoint,
    window::{copy_window_info, kCGNullWindowID, kCGWindowLayer, kCGWindowListOptionOnScreenOnly, kCGWindowOwnerName},
};
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString, NSRunningApplication};
use objc2_foundation::NSString;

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

/// The app with a menu open, if any.
pub fn menu() -> Option<String> {
    let all = copy_window_info(kCGWindowListOptionOnScreenOnly, kCGNullWindowID)?;
    all.iter().find_map(|w| {
        // SAFETY: the list holds dictionaries with string keys, and these two keys are constants of the system.
        let (w, layer, owner) = unsafe {
            let w = CFDictionary::<CFString, core_foundation::base::CFType>::wrap_under_get_rule(w.cast());
            (w, CFString::wrap_under_get_rule(kCGWindowLayer), CFString::wrap_under_get_rule(kCGWindowOwnerName))
        };
        let level = w.find(&layer)?.downcast::<CFNumber>()?.to_i32()?;
        (level == MENU_LEVEL).then(|| w.find(&owner).and_then(|o| o.downcast::<CFString>()).map_or_else(|| "an app".into(), |o| o.to_string()))
    })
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
