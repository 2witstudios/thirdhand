//! Whether reading leaves anything behind in our own memory.
//!
//! What `malloc` says of itself isn't asked. On macOS 15 its count of bytes in use grew by up to 5.3 MB in 20,000 reads, in
//! some processes and in others not, while the blocks that `heap` found and what macOS counts as the process's memory stayed
//! the same (run 52188111303).

use std::collections::HashMap;
use std::ffi::c_int;
use std::process::Command;
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration;

use hands::Moment;
use mac_hands::clock;

mod steps;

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

/// What a measurement came to.
pub(crate) enum Told {
    /// The middle step in blocks adds nothing.
    Nothing,
    /// Less than counts as a loss.
    Flat,
    Lost(String),
    /// The machine was too slow for enough looks, so it is neither. It is named and counted in the end.
    TooSlow,
}

/// How many minutes the step of this program has on the hosted machine, if not 12. Said before [`END`] is asked for.
pub(crate) static STEP: OnceLock<u64> = OnceLock::new();

/// When all measurements of a program are over: 45 s before its step on the hosted machine is. In those it ends the look it is at, up to
/// some 15 s, does the tests that come after, some 5 s, and says what was too slow. `main` asks for it first, since it counts from then.
pub(crate) static END: LazyLock<Moment> = LazyLock::new(|| {
    let minutes = STEP.get().copied().unwrap_or(12);
    clock::now() + Duration::from_secs(minutes * 60 - 45)
});

/// What was too slow to tell.
static SLOW: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Says at the end of a run what it couldn't tell. `hosted.sh` shows these lines again.
pub(crate) fn say_what_was_too_slow() {
    let slow = SLOW.lock().unwrap();
    slow.iter().for_each(|what| println!("too slow to tell: {what}"));
    println!("{} measurements of memory were too slow to tell", slow.len());
}

/// Does it this often and looks at the memory in between. [`steps::lost`] says what counts as a loss. After [`END`] it looks no
/// more: a call of `heap` alone takes about 2 s, whatever there is to count.
pub(crate) fn grows(what: &str, times: usize, mut does: impl FnMut()) -> Told {
    let from = clock::now();
    let a_look = times / steps::MOST;
    if clock::now() < *END {
        (0..a_look * 2).for_each(|_| does());
    }
    // The room for what is kept is there before the first look: what `heap` says is some 60 to 100 KB long, and a text kept at each look
    // was itself taken for a loss (run 52202631041).
    let (mut blocks, mut all) = (Vec::with_capacity(steps::MOST), Vec::with_capacity(steps::MOST));
    let mut first = String::with_capacity(1 << 20);
    while blocks.len() < steps::MOST && clock::now() < *END {
        (0..a_look).for_each(|_| does());
        let now = heap();
        blocks.push(live(&now));
        all.push(footprint());
        if first.is_empty() {
            first.push_str(&now);
        }
    }
    let kb = |seen: &[usize]| seen.iter().map(|s| s / 1024).collect::<Vec<_>>();
    let took = clock::now().since(from);
    println!(
        "       {what}, {a_look} times a look: {:?} KB in blocks, {:?} KB in all, {took:.0?}",
        kb(&blocks),
        kb(&all)
    );
    if blocks.len() < steps::LEAST {
        println!("       {what}: too slow to tell, {} looks and not {}", blocks.len(), steps::LEAST);
        SLOW.lock().unwrap().push(what.to_owned());
        return Told::TooSlow;
    }
    let (more, pages) = (steps::middle(&blocks), steps::middle(&all));
    println!("       {what}: the middle step is {more} bytes in blocks, {pages} in all");
    if !steps::lost(&blocks, &all, a_look) {
        return if more <= 0 { Told::Nothing } else { Told::Flat };
    }
    let (before, last) = (sorts(&first), sorts(&heap()));
    // By how much they take.
    let size = |name: &str| name.split(' ').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or_default();
    let grown = last.into_iter().map(|(n, c)| (c - before.get(&n).copied().unwrap_or(0), n));
    let mut grown: Vec<_> = grown.map(|(more, n)| ((more as f64 * size(&n)) as i64, more, n)).collect();
    grown.sort_by_key(|(bytes, ..)| -bytes);
    let most = grown.iter().take(25);
    most.for_each(|(bytes, more, name)| println!("       {bytes} bytes more in {more} of {name}"));
    Told::Lost(format!("{what}: from look to look {more} bytes more in blocks, {pages} in all"))
}

pub(crate) fn stays_flat(what: &str, times: usize, does: impl FnMut()) {
    if let Told::Lost(more) = grows(what, times, does) {
        panic!("{more}");
    }
}
