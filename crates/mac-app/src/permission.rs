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

fn version() -> (isize, isize) {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    (version.majorVersion, version.minorVersion)
}

/// Whether this Mac's macOS lets the person choose single apps, and shows no window about it by itself.
pub fn by_app() -> bool {
    version() >= (27, 3)
}

/// What the person does under Privacy & Security in System Settings, in the words of this Mac's macOS.
pub fn to_do() -> &'static str {
    let (major, minor) = version();
    to_do_on(major, minor)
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
#[path = "../tests/unit/permission.rs"]
mod tests;
