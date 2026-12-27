//! Whether reading leaves anything behind in our own memory.

use std::collections::HashMap;
use std::ffi::{c_uint, c_void};
use std::process::Command;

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

/// How many of each sort of thing are on the heap, by the system's own tool.
fn sorts() -> HashMap<String, i64> {
    let out = Command::new("heap").arg(std::process::id().to_string()).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let sort = |line: &str| {
        let mut words = line.split_whitespace();
        let count = words.next()?.parse().ok()?;
        // How much they take together, and each.
        let name = words.skip(2).collect::<Vec<_>>().join(" ");
        Some((name, count))
    };
    text.lines().filter_map(sort).collect()
}

/// Does it this often and looks at the heap ten times. The least of the last five may be over the least of the first
/// five by a quarter of the smallest block there is for each time, so one block lost every time is found. The largest
/// step from one look to the next is left out: what is lost each time shows in every step, and macOS takes 16 KB for
/// itself once in a while and goes on with that (run 52107151201). Few times need some room.
pub(crate) fn stays_flat(what: &str, times: usize, mut does: impl FnMut()) {
    const SMALLEST: usize = 16;
    const ROOM: usize = 16 * 1024;
    (0..times / 5).for_each(|_| does());
    let before = sorts();
    let seen: Vec<usize> = (0..10)
        .map(|_| {
            (0..times / 10).for_each(|_| does());
            in_use()
        })
        .collect();
    println!("       {what}, {times} times: {:?} KB", seen.iter().map(|s| s / 1024).collect::<Vec<_>>());
    let least = |seen: &[usize]| seen.iter().min().copied().unwrap_or_default();
    let step = seen.windows(2).map(|two| two[1].saturating_sub(two[0])).max().unwrap_or_default();
    let more = least(&seen[5..]).saturating_sub(least(&seen[..5])).saturating_sub(step);
    let limit = ROOM.max(times * SMALLEST / 4);
    if more >= limit {
        let mut grown: Vec<_> =
            sorts().into_iter().map(|(n, c)| (c - before.get(&n).copied().unwrap_or(0), n)).collect();
        grown.sort_by_key(|(more, _)| -more);
        grown.iter().take(12).for_each(|(more, name)| println!("       {more} more of {name}"));
    }
    assert!(more < limit, "{what}: {more} bytes more, {} for each time", more / (times / 2));
}
