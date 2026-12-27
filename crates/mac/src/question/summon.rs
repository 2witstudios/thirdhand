//! The combination of keys that moves the focus to the question, from whatever app is in front. It answers
//! nothing, so it doesn't matter who pressed it.
//!
//! Control-Shift-Command-Space: without Option, so it writes no letter on any layout; without Control and Option
//! together, which are VoiceOver's; and Space is in the same place under the same name everywhere. That macOS
//! itself has no use for it is looked up on hosted Macs (`tests/question.rs`).

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::null_mut;

/// What the person is told to press.
pub const KEYS: &str = "Control-Shift-Command-Space";
/// The same for the system: the key, and the three with it as Carbon counts them.
pub const SPACE: u32 = 49;
/// Command, Shift and Control.
pub const WITH: u32 = 0x100 | 0x200 | 0x1000;

#[repr(C)]
struct EventType(u32, u32);
#[repr(C)]
struct HotKeyId(u32, u32);
type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

// Old, but not deprecated, and the only way that needs no permission.
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: usize,
        types: *const EventType,
        data: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        with: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
}

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;

thread_local! {
    static LISTENS: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "C" fn pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 {
    super::panel::focus();
    0
}

/// The combination, for as long as this is kept. On the main thread.
pub(super) struct Summons(*mut c_void);

impl Summons {
    /// Nothing if the system won't have it, such as when another program has it for itself.
    pub(super) fn new() -> Option<Summons> {
        let mut key = null_mut();
        // SAFETY: these are the shapes in Carbon's headers. What is pointed to outlives the calls, and the handler
        // lives as long as the process.
        unsafe {
            let target = GetApplicationEventTarget();
            if !LISTENS.get() {
                let one = EventType(KEYBOARD, PRESSED);
                if InstallEventHandler(target, pressed, 1, &raw const one, null_mut(), null_mut()) != 0 {
                    return None;
                }
                LISTENS.set(true);
            }
            let id = HotKeyId(u32::from_be_bytes(*b"hand"), 1);
            (RegisterEventHotKey(SPACE, WITH, id, target, 0, &raw mut key) == 0).then_some(Summons(key))
        }
    }
}

impl Drop for Summons {
    fn drop(&mut self) {
        // SAFETY: it came from registering, and is given back once.
        unsafe { UnregisterEventHotKey(self.0) };
    }
}
