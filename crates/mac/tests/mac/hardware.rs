//! What a person does with the keys and the pointer, as from the hardware.

use std::ptr::NonNull;
use std::time::Duration;

use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFRetained, CFString, CFType, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};

/// Clicks near the left end of this, where its first letters are.
pub(crate) fn press(el: &AXUIElement) {
    let pair = |what, kind| {
        let mut to = [0f64; 2];
        let value = get(el, what)?.downcast::<AXValue>().ok()?;
        // SAFETY: a point and a size are two numbers each, and the kind is checked by the call.
        unsafe { value.value(kind, NonNull::from(&mut to).cast()) }.then_some(to)
    };
    let (Some(at), Some(size)) =
        (pair("AXPosition", AXValueType::CGPoint), pair("AXSize", AXValueType::CGSize))
    else {
        return println!("       it doesn't say where it is");
    };
    let to = CGPoint::new(at[0] + 12.0, at[1] + size[1] / 2.0);
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let (button, down, up) = (CGMouseButton::Left, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp);
    for kind in [CGEventType::MouseMoved, down, up] {
        let event = CGEvent::new_mouse_event(source.as_deref(), kind, to, button);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::park_timeout(Duration::from_millis(60));
    }
    // Two within a moment would be a double click.
    std::thread::park_timeout(Duration::from_millis(1200));
}

/// A key, with Command or without. Command goes down before it and up after it, as by a hand: macOS takes it as held until something says
/// that it is up, and a click is then one with Command.
pub(crate) fn key(code: u16, command: bool) {
    const COMMAND: u16 = 55;
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let held = if command { CGEventFlags::MaskCommand } else { CGEventFlags::empty() };
    let all = [
        (COMMAND, true, held),
        (code, true, held),
        (code, false, held),
        (COMMAND, false, CGEventFlags::empty()),
    ];
    for (code, down, flags) in all.into_iter().filter(|(code, ..)| command || *code != COMMAND) {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(key.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
    }
}

fn get(el: &AXUIElement, what: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the name outlives the call, and the place is ours.
    let said = unsafe { el.copy_attribute_value(&CFString::from_str(what), NonNull::from(&mut out)) };
    // SAFETY: we own what a call named "copy" gives.
    let value = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) });
    value.filter(|_| said == AXError::Success)
}
