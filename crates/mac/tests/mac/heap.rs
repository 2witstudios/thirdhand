//! Whether reading leaves anything behind in our own memory.
//!
//! What `malloc` says of itself isn't asked. On macOS 15 its count of bytes in use grew by up to 5.3 MB in 20,000 reads, in
//! some processes and in others not, while the blocks that `heap` found and what macOS counts as the process's memory stayed
//! the same (run 52188111303).

use std::collections::HashMap;
use std::ffi::c_int;
use std::process::Command;

/// What macOS says of a process, version 0 in `sys/resource.h`.
#[repr(C)]
#[derive(Default)]
struct Usage {
    id: [u8; 16],
    times_and_counts: [u64; 6],
    resident: u64,
    footprint: u64,
    began_and_ended: [u64; 2],
}

unsafe extern "C" {
    fn proc_pid_rusage(pid: c_int, version: c_int, to: *mut Usage) -> c_int;
}

/// The bytes that count as this process's memory, also those that no `malloc` gave.
fn footprint() -> usize {
    let mut now = Usage::default();
    // SAFETY: it fills what version 0 has, and that is what it is given.
    let said = unsafe { proc_pid_rusage(std::process::id().try_into().unwrap(), 0, &raw mut now) };
    assert_eq!(said, 0, "macOS says nothing of this process");
    now.footprint.try_into().unwrap()
}

/// What `heap`, one of the system's own tools, finds in this process.
fn heap() -> String {
    let out = Command::new("heap").arg("-showSizes").arg(std::process::id().to_string()).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// All blocks together, in bytes: `All zones: 182 nodes (10000 bytes)`.
fn live(heap: &str) -> usize {
    let all = heap
        .lines()
        .find_map(|l| l.strip_prefix("All zones: ")?.strip_suffix(" bytes)")?.split_once(" nodes ("));
    all.and_then(|(_, bytes)| bytes.parse().ok()).unwrap_or_else(|| panic!("`heap` says no sum:\n{heap}"))
}

/// How many of each sort and size there are.
fn sorts(heap: &str) -> HashMap<String, i64> {
    let sort = |line: &str| {
        let mut words = line.split_whitespace();
        let count = words.next()?.parse().ok()?;
        // How much they take together. Then how much each does, and what it is.
        let name = words.skip(1).collect::<Vec<_>>().join(" ");
        Some((name, count))
    };
    heap.lines().filter_map(sort).collect()
}

/// How much more there was in the last five of ten looks than in the first five, by the least of each. The largest step from one
/// look to the next is left out: what is lost each time shows in every step, and a table that grows does so once.
fn more(seen: &[usize]) -> usize {
    let least = |seen: &[usize]| seen.iter().min().copied().unwrap_or_default();
    let step = seen.windows(2).map(|two| two[1].saturating_sub(two[0])).max().unwrap_or_default();
    least(&seen[5..]).saturating_sub(least(&seen[..5])).saturating_sub(step)
}

/// Does it this often and looks ten times. The blocks may be more by a quarter of the smallest one there is for each time, so
/// one block lost every time is found. Few times need some room. The footprint goes up and down by itself, so it has 1 MB: it is
/// there for what no `malloc` gave, and the least of that is a page of 16 KB.
pub(crate) fn grows(what: &str, times: usize, mut does: impl FnMut()) -> Option<String> {
    const SMALLEST: usize = 16;
    const ROOM: usize = 16 * 1024;
    const PAGES: usize = 1024 * 1024;
    (0..times / 5).for_each(|_| does());
    let before = sorts(&heap());
    let mut last = String::new();
    let looks = (0..10).map(|_| {
        (0..times / 10).for_each(|_| does());
        last = heap();
        (live(&last), footprint())
    });
    let (blocks, all): (Vec<_>, Vec<_>) = looks.unzip();
    let kb = |seen: &[usize]| seen.iter().map(|s| s / 1024).collect::<Vec<_>>();
    println!("       {what}, {times} times: {:?} KB in blocks, {:?} KB in all", kb(&blocks), kb(&all));
    let (lost, pages) = (more(&blocks), more(&all));
    let each = |more: usize| more / (times / 2);
    println!("       {what}: {} bytes lost each time in blocks, {} in all", each(lost), each(pages));
    if lost < ROOM.max(times * SMALLEST / 4) && pages < PAGES {
        return None;
    }
    // By how much they take.
    let size = |name: &str| name.split(' ').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or_default();
    let grown = sorts(&last).into_iter().map(|(n, c)| (c - before.get(&n).copied().unwrap_or(0), n));
    let mut grown: Vec<_> = grown.map(|(more, n)| ((more as f64 * size(&n)) as i64, more, n)).collect();
    grown.sort_by_key(|(bytes, ..)| -bytes);
    let most = grown.iter().take(25);
    most.for_each(|(bytes, more, name)| println!("       {bytes} bytes more in {more} of {name}"));
    Some(format!("{what}: {lost} bytes more in blocks, {pages} in all"))
}

pub(crate) fn stays_flat(what: &str, times: usize, does: impl FnMut()) {
    if let Some(more) = grows(what, times, does) {
        panic!("{more}");
    }
}
