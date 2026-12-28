use super::*;

#[test]
fn only_a_device_in_the_persons_hand_counts() {
    let from = |device, origin| counts(INPUT_MESSAGE_SOURCE { deviceType: device, originId: origin });
    assert!(from(IMDT_MOUSE, IMO_HARDWARE) && from(IMDT_TOUCH, IMO_HARDWARE));
    // Made by a program, by Windows, or posted.
    for origin in [IMO_INJECTED, IMO_SYSTEM, IMO_UNAVAILABLE] {
        assert!(!from(IMDT_MOUSE, origin) && !from(IMDT_TOUCH, origin));
    }
    // Keys never answer.
    assert!(!from(IMDT_KEYBOARD, IMO_HARDWARE) && !from(IMDT_UNAVAILABLE, IMO_HARDWARE));
    assert!(!by_hand(), "no message at all");
}
