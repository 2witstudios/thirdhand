//! Whether reading leaves anything behind in our own memory.

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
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

#[allow(dead_code)]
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
        // By how much they take: the names in `before` were made after that look, so by number they come first themselves.
        let size =
            |name: &str| name.split(' ').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or_default();
        let grown = sorts().into_iter().map(|(n, c)| (c - before.get(&n).copied().unwrap_or(0), n));
        let mut grown: Vec<_> = grown.map(|(more, n)| ((more as f64 * size(&n)) as i64, more, n)).collect();
        grown.sort_by_key(|(bytes, ..)| -bytes);
        println!(
            "       {} bytes more in all, by `heap`",
            grown.iter().map(|(bytes, ..)| bytes).sum::<i64>()
        );
        let most = grown.iter().take(25);
        most.for_each(|(bytes, more, name)| println!("       {bytes} bytes more in {more} of {name}"));
    }
    let fine = known.map_or(more < limit, |known| each <= known);
    assert!(fine, "{what}: {more} bytes more, {each} for each time");
}

/// As in `sys/resource.h`, version 0.
#[repr(C)]
#[derive(Default)]
struct Usage {
    uuid: [u8; 16],
    times: [u64; 6],
    resident: u64,
    footprint: u64,
    began: [u64; 2],
}

unsafe extern "C" {
    fn proc_pid_rusage(pid: c_int, version: c_int, to: *mut Usage) -> c_int;
    fn malloc_get_all_zones(task: c_uint, reader: *const c_void, to: *mut *const *mut c_void, count: *mut c_uint) -> c_int;
    fn malloc_get_zone_name(zone: *mut c_void) -> *const c_char;
    fn malloc_zone_pressure_relief(zone: *mut c_void, goal: usize) -> usize;
}

/// One line: what `malloc` says in all and by zone, what `heap` finds, and what macOS counts as this process's memory.
fn line(what: &str) {
    let mut usage = Usage::default();
    // SAFETY: it fills what version 0 has.
    let said = unsafe { proc_pid_rusage(std::process::id() as c_int, 0, &raw mut usage) };
    assert_eq!(said, 0);
    let all = in_use();
    let (mut zones, mut count) = (std::ptr::null(), 0);
    // SAFETY: no reader means this process, and the list belongs to malloc.
    assert_eq!(unsafe { malloc_get_all_zones(0, std::ptr::null(), &raw mut zones, &raw mut count) }, 0);
    let each: Vec<String> = (0..count as usize).map(|n| {
        let mut now = Statistics::default();
        // SAFETY: a zone from that list, and its name.
        let name = unsafe {
            let zone = *zones.add(n);
            malloc_zone_statistics(zone, &raw mut now);
            let name = malloc_get_zone_name(zone);
            if name.is_null() { "?".into() } else { CStr::from_ptr(name).to_string_lossy().into_owned() }
        };
        format!("{name} {} in {} blocks, {} taken", now.in_use, now.blocks, now.allocated)
    }).collect();
    let heap = tool("heap", &[]);
    let nodes: Vec<&str> = heap.lines().filter(|l| l.contains("nodes") && l.contains("bytes")).collect();
    println!("MEMORY {what}: in_use {all}, footprint {}, resident {}, heap {nodes:?}, zones {each:?}", usage.footprint, usage.resident);
}

pub(crate) fn measure(mut does: impl FnMut()) {
    line("before");
    line("before, once more");
    (0..1000).for_each(|_| does());
    line("0");
    let before = sorts();
    for n in 1..=10 {
        (0..2000).for_each(|_| does());
        line(&(n * 2000).to_string());
    }
    std::thread::park_timeout(std::time::Duration::from_secs(5));
    line("5 s later");
    // SAFETY: all zones, as much as they can.
    let freed = unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    line(&format!("after the pressure relief, which freed {freed}"));
    let mut grown: Vec<_> = sorts().into_iter().map(|(n, c)| (c - before.get(&n).copied().unwrap_or(0), n)).filter(|g| g.0 != 0).collect();
    grown.sort_by_key(|g| -g.0);
    grown.iter().take(15).for_each(|(more, name)| println!("       {more} more of {name}"));
}
