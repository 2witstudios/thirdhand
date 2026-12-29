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

const HELD: [(u16, CGEventFlags); 4] = [
    (59, CGEventFlags::MaskControl),
    (58, CGEventFlags::MaskAlternate),
    (56, CGEventFlags::MaskShift),
    (55, CGEventFlags::MaskCommand),
];

/// A key, with Command or without.
pub(crate) fn key(code: u16, command: bool) {
    let with = if command { CGEventFlags::MaskCommand } else { CGEventFlags::empty() };
    chord(code, with, 0, &|e| CGEvent::post(CGEventTapLocation::HIDEventTap, Some(e)));
}

/// A key with others held. Command and the like go down before it and up after it, as by a hand: macOS takes them as held until something says
/// that they are up. A click is then one with Command, and thirdhand waits for whoever holds one: the test after this one was told for
/// minutes that the person is busy (run 52488502846).
pub(crate) fn chord(code: u16, with: CGEventFlags, pause: u64, post: &dyn Fn(&CGEvent)) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let send = |code, down, flags| {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down).unwrap();
        CGEvent::set_flags(Some(&key), flags);
        post(&key);
    };
    let held: Vec<_> = HELD.into_iter().filter(|(_, flag)| with.contains(*flag)).collect();
    let mut now = CGEventFlags::empty();
    for (other, flag) in &held {
        now |= *flag;
        send(*other, true, now);
    }
    for down in [true, false] {
        send(code, down, with);
        std::thread::park_timeout(Duration::from_millis(pause));
    }
    for (other, flag) in held {
        now &= !flag;
        send(other, false, now);
    }
}

/// Whether macOS takes a key like Command as held, as an earlier test can leave it. The hands wait for as long as one is.
pub(crate) fn holds() -> bool {
    let now = CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState);
    HELD.into_iter().any(|(_, flag)| now.contains(flag))
}

fn get(el: &AXUIElement, what: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the name outlives the call, and the place is ours.
    let said = unsafe { el.copy_attribute_value(&CFString::from_str(what), NonNull::from(&mut out)) };
    // SAFETY: we own what a call named "copy" gives.
    let value = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) });
    value.filter(|_| said == AXError::Success)
}
