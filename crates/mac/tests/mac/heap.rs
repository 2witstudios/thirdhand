//! Whether reading leaves anything behind in our own memory.

use std::ffi::{c_uint, c_void};

/// What `malloc` says of itself, as in `malloc/malloc.h`.
#[repr(C)]
#[derive(Default)]
struct Statistics {
    blocks: c_uint,
    in_use: usize,
    most_in_use: usize,
    allocated: usize,
}

unsafe extern "C" {
    fn malloc_zone_statistics(zone: *mut c_void, to: *mut Statistics);
}

fn in_use() -> usize {
    let mut now = Statistics::default();
    // SAFETY: no zone means all of them, and what it fills has the header's fields.
    unsafe { malloc_zone_statistics(std::ptr::null_mut(), &raw mut now) };
    now.in_use
}

/// Does it this often and looks at the heap ten times. The least of the last five may be over the least of the first
/// five by a quarter of the smallest block there is for each time, so one block lost every time is found. Few times
/// need some room, since the heap goes up and down by itself.
pub(crate) fn stays_flat(what: &str, times: usize, does: &mut dyn FnMut()) {
    const SMALLEST: usize = 16;
    const ROOM: usize = 16 * 1024;
    (0..times / 5).for_each(|_| does());
    let seen: Vec<usize> = (0..10)
        .map(|_| {
            (0..times / 10).for_each(|_| does());
            in_use()
        })
        .collect();
    println!("       {what}, {times} times: {:?} KB", seen.iter().map(|s| s / 1024).collect::<Vec<_>>());
    let least = |seen: &[usize]| seen.iter().min().copied().unwrap_or_default();
    let more = least(&seen[5..]).saturating_sub(least(&seen[..5]));
    let limit = ROOM.max(times * SMALLEST / 4);
    println!("       {what}: {} for each time", more / (times / 2));
    assert!(more < limit, "{what}: {more} bytes more, {} for each time", more / (times / 2));
}
