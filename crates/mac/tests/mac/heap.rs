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

/// What one of the system's own tools says of this process.
fn tool(name: &str, with: &[&str]) -> String {
    let out = Command::new(name).args(with).arg(std::process::id().to_string()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// How many of each sort and size are on the heap.
fn sorts() -> HashMap<String, i64> {
    let text = tool("heap", &["-showSizes"]);
    let sort = |line: &str| {
        let mut words = line.split_whitespace();
        let count = words.next()?.parse().ok()?;
        // How much they take together. Then how much each does, and what it is.
        let name = words.skip(1).collect::<Vec<_>>().join(" ");
        Some((name, count))
    };
    text.lines().filter_map(sort).collect()
}

/// Does it this often and looks at the heap ten times. The least of the last five may be over the least of the first
/// five by a quarter of the smallest block there is for each time, so one block lost every time is found. The largest
/// step from one look to the next is left out: what is lost each time shows in every step, and macOS takes 16 KB for
/// itself once in a while and goes on with that (run 52107151201). Few times need some room.
/// If it is `known` to lose something, it may be that many bytes each time.
pub(crate) fn stays_flat(what: &str, times: usize, known: Option<usize>, mut does: impl FnMut()) {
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
    let each = more / (times / 2);
    println!(
        "       {what}: {each} bytes lost each time{}",
        known.map_or(String::new(), |k| format!(", up to {k} are known"))
    );
    if more >= limit {
        let mut grown: Vec<_> =
            sorts().into_iter().map(|(n, c)| (c - before.get(&n).copied().unwrap_or(0), n)).collect();
        grown.sort_by_key(|(more, _)| -more);
        grown.iter().take(12).for_each(|(more, name)| println!("       {more} more of {name}"));
        // Whether nothing points to them any more, or we keep them.
        let lost = tool("leaks", &[]);
        lost.lines().filter(|l| l.contains("leak")).take(12).for_each(|l| println!("       {}", l.trim()));
        // Who asked for it, if `MallocStackLogging` is set. Addresses are of no use.
        let at = lost.lines().skip_while(|l| !l.contains("STACK OF")).take(150);
        let named =
            |l: &str| l.split_whitespace().filter(|w| !w.starts_with("0x")).collect::<Vec<_>>().join(" ");
        at.for_each(|l| println!("       {}", named(l)));
    }
    let fine = known.map_or(more < limit, |known| each <= known);
    assert!(fine, "{what}: {more} bytes more, {each} for each time");
}
