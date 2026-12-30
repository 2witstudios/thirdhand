//! The system's own milliseconds, and when it last noted something done by hand.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::SeqCst;

use engine::hands::Moment;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

use crate::clock;

/// The system's milliseconds.
pub(crate) fn tick() -> u64 {
    // SAFETY: takes nothing.
    unsafe { GetTickCount64() }
}

/// What it said then.
pub(crate) fn ticked(then: Moment) -> u64 {
    tick().saturating_sub(clock::now().since(then).as_millis() as u64)
}

/// The system's own note of the last thing done, heard or not. It counts the pointer's moves too.
pub(crate) fn last_input() -> u64 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: the structure says its own size.
    let known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
    in_full(known.then_some(last.dwTime), tick())
}

/// That time has 32 bits and begins anew after 49.7 days. One that isn't known, or lies ahead, is taken for now.
pub(crate) fn in_full(time: Option<u32>, now: u64) -> u64 {
    let ago = time.map_or(0, |t| (now as u32).wrapping_sub(t));
    if ago <= i32::MAX as u32 { now.saturating_sub(ago.into()) } else { now }
}

/// Notes until when all is heard, now that this is. A move can be stamped later than the last thing the system noted, which may be a click
/// still to come. Hardly anybody clicks within 16 ms of a key, and whoever types would be waited for all the time.
pub(crate) fn note(heard: &AtomicU64, message: u64, last: u64, key: bool) {
    heard.fetch_max(message.min(last) + u64::from(key), SeqCst);
}
