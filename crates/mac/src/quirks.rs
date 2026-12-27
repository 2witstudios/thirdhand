//! Every wait that isn't for an event, and every way round something macOS does, each with its reason.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::time::Duration;

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType};

/// How long to wait for the main thread to give the list of apps. It answers at once unless it is busy, and
/// nothing slow may run there; the front was reported 1 s late when something did (`docs/mac.md`).
pub(crate) const MAIN_THREAD: Duration = Duration::from_millis(250);

/// Brings an app forward without any of its windows, by the window server's own call. False if there is no
/// such call or it says no; whether the app came is for the report to say.
///
/// Only for giving the front back when `activate` didn't: on macOS 27.2 that was seen to do nothing for a Finder
/// without a window (<https://github.com/clintcan/macrdp/pull/382>). On 26 both work, 10 of 10 (run
/// 52054247279). The call is Apple's own and not documented, so it is looked up each time thirdhand starts, and
/// done without if it is gone.
pub fn bring_without_windows(run: u64) -> bool {
    /// How the system numbered processes before they had the numbers we know.
    #[repr(C)]
    #[derive(Default)]
    struct Serial(u32, u32);
    type SetFront = unsafe extern "C" fn(*mut Serial, u32, u32) -> i32;
    type SerialOf = unsafe extern "C" fn(i32, *mut Serial) -> i32;
    /// "No windows", as CoreProcess calls it.
    const NO_WINDOWS: u32 = 0x400;

    static CALLS: OnceLock<Option<(SetFront, SerialOf)>> = OnceLock::new();
    let calls = CALLS.get_or_init(|| {
        let set = symbol(
            c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight",
            c"_SLPSSetFrontProcessWithOptions",
        )?;
        let of = symbol(
            c"/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices",
            c"GetProcessForPID",
        )?;
        // SAFETY: these are the shapes the two have had since before macOS 10.9. The first takes a process, a
        // window or 0, and options; the second a process number and where to write.
        Some(unsafe {
            (
                std::mem::transmute::<NonNull<c_void>, SetFront>(set),
                std::mem::transmute::<NonNull<c_void>, SerialOf>(of),
            )
        })
    });
    let (Some((set, of)), Ok(pid)) = (calls, i32::try_from(run)) else { return false };
    let mut serial = Serial::default();
    // SAFETY: both get a place of ours that outlives the call.
    unsafe { of(pid, &raw mut serial) == 0 && set(&raw mut serial, 0, NO_WINDOWS) == 0 }
}

/// Asks something in a window for these of itself and of all that is in it, in one question. Gives what each
/// said, or nothing if there is no such call or it says no: then each is asked by itself.
///
/// SwiftUI builds a row that is out of view anew for every question about it, 1 to 2 ms each. This way it does
/// so once: the 60 rows of a window were read in 0.24 and 0.23 s and not in 0.62 and 0.75 (macOS 15 and 26, run
/// 52059491608). A page in Chrome took 6 and 4 ms and not 10 and 8 (run 52065890289). It can't be ended halfway: its
/// own limits on depth and length did nothing, so it is only for what is known to be small.
///
/// The call is Apple's own and in no header, though its libraries list it.
pub(crate) fn whole(el: &AXUIElement, names: &CFArray) -> Option<CFRetained<CFDictionary<CFType, CFType>>> {
    type CopyHierarchy = unsafe extern "C" fn(
        *const AXUIElement,
        *const CFArray,
        *const CFDictionary,
        *mut *mut CFType,
    ) -> i32;
    struct Call(CopyHierarchy, &'static CFString);
    // SAFETY: code and a constant string, which nobody changes.
    unsafe impl Send for Call {}
    // SAFETY: the same.
    unsafe impl Sync for Call {}
    const LIBRARY: &CStr = c"/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices";
    static CALL: OnceLock<Option<Call>> = OnceLock::new();
    let Call(call, why) = CALL
        .get_or_init(|| {
            let found = symbol(LIBRARY, c"AXUIElementCopyHierarchy")?;
            let why = symbol(LIBRARY, c"kAXUIElementCopyHierarchyReturnAttributeErrorsKey")?;
            // SAFETY: its own code, on macOS 27.2, takes an element, names, options or nothing, and where to write. The
            // other is a constant that points to a string, for as long as the process lives.
            Some(unsafe {
                Call(
                    std::mem::transmute::<NonNull<c_void>, CopyHierarchy>(found),
                    why.cast::<Option<&'static CFString>>().read()?,
                )
            })
        })
        .as_ref()?;
    // What couldn't be said comes with the reason.
    let options = CFDictionary::<CFString, CFBoolean>::from_slices(&[why], &[CFBoolean::new(true)]);
    let mut out = std::ptr::null_mut();
    // SAFETY: what goes in lives as long as the call, and `out` is ours.
    let error = unsafe { call(el, names, options.as_opaque(), &raw mut out) };
    // SAFETY: what it gives belongs to us, and is let go of in the end.
    let given = NonNull::new(out).map(|p| unsafe { CFRetained::from_raw(p) })?;
    let given = given.downcast::<CFDictionary>().ok().filter(|_| error == 0)?;
    // SAFETY: Accessibility gives CF objects only, and each is looked at before it is used.
    Some(unsafe { CFRetained::cast_unchecked(given) })
}

/// Looks up a call by its name, in a library that is there on every Mac.
fn symbol(library: &CStr, name: &CStr) -> Option<NonNull<c_void>> {
    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const LAZY: c_int = 1;
    // SAFETY: both names end in a zero, and a library that wasn't found isn't asked.
    unsafe {
        let library = dlopen(library.as_ptr(), LAZY);
        if library.is_null() { None } else { NonNull::new(dlsym(library, name.as_ptr())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_missing_is_done_without() {
        assert!(symbol(c"/no/such/library", c"dlsym").is_none());
        assert!(symbol(c"/usr/lib/libSystem.B.dylib", c"no_such_call").is_none());
        assert!(symbol(c"/usr/lib/libSystem.B.dylib", c"dlsym").is_some());
        // No process has this number, so nothing is brought forward.
        assert!(!bring_without_windows(u64::MAX));
    }
}
