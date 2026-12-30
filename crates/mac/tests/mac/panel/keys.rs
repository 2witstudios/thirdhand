//! A key of the person's, and that none is held after it.

use std::time::{Duration, Instant};

use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};

/// Which keys like Command macOS takes as held. No step gets the front as long as one is.
fn holds() -> CGEventFlags {
    let all = CGEventFlags::MaskCommand
        | CGEventFlags::MaskShift
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate;
    CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState) & all
}

/// A key of the person's, as from the hardware.
pub(crate) fn key(code: u16, held: CGEventFlags) {
    assert!(holds().is_empty(), "a key is held before {code} is pressed: {:?}", holds());
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let send = |code, down, flags| {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(key.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
    };
    // Shift and Command go down before it and up after it, as by a hand: else macOS takes them as held from then on, and the hands
    // wait for whoever holds one (run 52584617311, where the test after this one didn't begin).
    let with = [(56, CGEventFlags::MaskShift), (55, CGEventFlags::MaskCommand)];
    let with = with.into_iter().filter(|(_, flag)| held.contains(*flag));
    with.clone().for_each(|(key, _)| send(key, true, held));
    [true, false].into_iter().for_each(|down| send(code, down, held));
    with.for_each(|(key, _)| send(key, false, CGEventFlags::empty()));
    if held.is_empty() {
        return;
    }
    let sent = Instant::now();
    // Asked at once it could say what was before the key.
    std::thread::park_timeout(Duration::from_millis(30));
    while !holds().is_empty() {
        assert!(sent.elapsed() < Duration::from_secs(1), "after {code} this is still held: {:?}", holds());
        std::thread::park_timeout(Duration::from_millis(10));
    }
    println!("       key {code} went with {held:?}, and nothing is held {:?} after it", sent.elapsed());
}
