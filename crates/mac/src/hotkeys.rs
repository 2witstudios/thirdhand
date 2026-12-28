//! Combinations of keys that this program hears of whatever app is in front. macOS gives all of them to one handler,
//! which tells them apart by their number.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;

/// Command, Shift, Option and Control, as Carbon counts them.
pub(crate) const COMMAND: u32 = 0x100;
pub(crate) const SHIFT: u32 = 0x200;
pub(crate) const OPTION: u32 = 0x800;
pub(crate) const CONTROL: u32 = 0x1000;

#[repr(C)]
struct EventType(u32, u32);
#[repr(C)]
#[derive(Clone, Copy, Default)]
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
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        want: u32,
        given: *mut u32,
        room: usize,
        size: *mut usize,
        out: *mut c_void,
    ) -> i32;
}

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;
const DIRECT: u32 = u32::from_be_bytes(*b"----");
const ID: u32 = u32::from_be_bytes(*b"hkid");
const OURS: u32 = u32::from_be_bytes(*b"hand");
const NOT_HANDLED: i32 = -9874;
/// Nobody else hears of the combination.
const ALONE: u32 = 1;

type Does = Rc<dyn Fn()>;

/// What each number does.
#[derive(Default)]
struct Table {
    listens: bool,
    last: u32,
    does: Vec<(u32, Does)>,
}

impl Table {
    fn add(&mut self, does: Does) -> u32 {
        self.last += 1;
        self.does.push((self.last, does));
        self.last
    }

    fn of(&self, id: HotKeyId) -> Option<Does> {
        let its = self.does.iter().find(|(number, _)| id.0 == OURS && id.1 == *number);
        its.map(|(_, does)| Rc::clone(does))
    }
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::default();
}

unsafe extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut id = HotKeyId::default();
    // SAFETY: an event that macOS gave for the length of this call, and a place of ours with room for what is asked.
    let error = unsafe {
        GetEventParameter(
            event,
            DIRECT,
            ID,
            null_mut(),
            size_of::<HotKeyId>(),
            null_mut(),
            (&raw mut id).cast(),
        )
    };
    // The table is free again before it is done, since that may add or drop one.
    match TABLE.with_borrow(|t| t.of(id)).filter(|_| error == 0) {
        Some(does) => does(),
        None => return NOT_HANDLED,
    }
    0
}

/// A combination, for as long as this is kept. Only on the main thread.
pub(crate) struct HotKey {
    key: *mut c_void,
    id: u32,
}

impl HotKey {
    /// Nothing if the system won't have it. Another program may hear of the same one, unless it took it for itself alone:
    /// then we never do, and only [`is_taken`] says so.
    pub(crate) fn new(key: u32, with: u32, does: impl Fn() + 'static) -> Option<HotKey> {
        // SAFETY: these are the shapes in Carbon's headers. What is pointed to outlives the call, and the handler lives as
        // long as the process.
        let listens = TABLE.with_borrow(|t| t.listens)
            || unsafe {
                let one = EventType(KEYBOARD, PRESSED);
                InstallEventHandler(
                    GetApplicationEventTarget(),
                    pressed,
                    1,
                    &raw const one,
                    null_mut(),
                    null_mut(),
                ) == 0
            };
        TABLE.with_borrow_mut(|t| t.listens = listens);
        if !listens {
            return None;
        }
        let id = TABLE.with_borrow_mut(|t| t.add(Rc::new(does)));
        let ours = register(key, with, id, 0);
        if ours.is_none() {
            forget(id);
        }
        ours.map(|key| HotKey { key, id })
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: it came from registering, and is given back once.
        unsafe { UnregisterEventHotKey(self.key) };
        forget(self.id);
    }
}

fn forget(id: u32) {
    TABLE.with_borrow_mut(|t| t.does.retain(|(number, _)| *number != id));
}

fn register(key: u32, with: u32, id: u32, options: u32) -> Option<*mut c_void> {
    let mut out = null_mut();
    // SAFETY: the shape in Carbon's headers, and a place of ours.
    let error = unsafe {
        RegisterEventHotKey(key, with, HotKeyId(OURS, id), GetApplicationEventTarget(), options, &raw mut out)
    };
    (error == 0).then_some(out)
}

/// Whether another program has this combination for itself alone. macOS gives it to nobody else then, but it does if others
/// only share it. So that is tried, and given back at once. Always true if this program has it itself.
pub(crate) fn is_taken(key: u32, with: u32) -> bool {
    match register(key, with, 0, ALONE) {
        Some(ours) => {
            // SAFETY: it came from registering, and is given back once.
            unsafe { UnregisterEventHotKey(ours) };
            false
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn each_combination_does_its_own() {
        let (mut table, count) = (Table::default(), Rc::new(Cell::new([0, 0])));
        let adds = |which: usize| {
            let count = Rc::clone(&count);
            Rc::new(move || {
                let mut now = count.get();
                now[which] += 1;
                count.set(now);
            })
        };
        let (one, two) = (table.add(adds(0)), table.add(adds(1)));
        table.of(HotKeyId(OURS, two)).unwrap()();
        assert_eq!(count.get(), [0, 1]);
        table.of(HotKeyId(OURS, one)).unwrap()();
        assert_eq!(count.get(), [1, 1]);
        assert!(table.of(HotKeyId(OURS, 9)).is_none() && table.of(HotKeyId(7, one)).is_none());
        table.does.retain(|(number, _)| *number != one);
        assert!(table.add(adds(0)) > two, "a number never comes to mean something else");
    }
}
