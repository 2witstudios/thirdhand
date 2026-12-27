//! Asking the person for the permission to use other apps.

use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_foundation::NSProcessInfo;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: &'static CFString;
    fn AXIsProcessTrustedWithOptions(options: &CFDictionary) -> u8;
}

/// Has macOS put up its own window about it, with a button that leads to the switch in System Settings. It doesn't wait
/// for the person.
pub fn ask() {
    // SAFETY: a constant of Apple's, the one key this takes, with the yes or no that it wants.
    unsafe {
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
        AXIsProcessTrustedWithOptions(options.as_opaque());
    }
}

/// What the person does under Privacy & Security in System Settings, in the words of this Mac's macOS.
pub fn to_do() -> &'static str {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    to_do_on(version.majorVersion, version.minorVersion)
}

/// The same for any version. macOS 27 renamed the page, and 27.3 has none any more with one switch for all apps.
fn to_do_on(major: isize, minor: isize) -> &'static str {
    match (major, minor) {
        (..=26, _) => "Accessibility, they turn on Third Hand",
        (27, ..=2) => "Device Control and Data Access, they turn on Third Hand",
        _ => "System & App Protection Override, they add Third Hand and choose the apps it may use",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_those_of_the_macos_it_runs_on() {
        for (version, page) in [
            ((15, 8), "Accessibility,"),
            ((26, 7), "Accessibility,"),
            ((27, 0), "Device Control and Data Access,"),
            ((27, 2), "Device Control and Data Access,"),
            ((27, 3), "System & App Protection Override,"),
            ((28, 0), "System & App Protection Override,"),
        ] {
            assert!(to_do_on(version.0, version.1).starts_with(page), "{version:?}");
        }
        assert!(!to_do().is_empty());
    }
}
