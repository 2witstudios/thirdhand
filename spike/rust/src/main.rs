//! One half of the comparison; `spike/swift/main.swift` is the other. Takes commands on stdin, one a line.
mod act;
#[cfg_attr(feature = "raw", path = "raw_ax.rs")]
#[cfg_attr(not(feature = "raw"), path = "objc2_ax.rs")]
mod ax;
mod session;
use objc2::rc::autoreleasepool;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::CFBoolean;
use session::Session;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

fn time(clock: libc::clockid_t) -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(clock, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}
fn clock() -> u64 { time(libc::CLOCK_UPTIME_RAW) }
/// The time of day, which the test apps stamp their changes with.
fn wall() -> u64 { time(libc::CLOCK_REALTIME) }
fn cpu() -> u64 { time(libc::CLOCK_PROCESS_CPUTIME_ID) }
#[repr(C)]
#[derive(Default)]
struct Usage { blocks: u32, in_use: usize, most: usize, allocated: usize }
unsafe extern "C" { fn malloc_zone_statistics(zone: *const libc::c_void, usage: *mut Usage); }
fn live() -> usize { let mut u = Usage::default(); unsafe { malloc_zone_statistics(std::ptr::null(), &mut u) }; u.in_use }
fn fnv(lines: &[String]) -> u64 { lines.iter().flat_map(|l| l.bytes().chain([10])).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }

fn main() {
    let pid: i32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).expect("a process ID");
    // As the prototype does, so a stuck app can't hold a read for the usual six seconds a call.
    unsafe { AXUIElement::new_system_wide().set_messaging_timeout(1.5) };
    let mut s = Session::new(pid);
    act::set(&s.app, "AXManualAccessibility", CFBoolean::new(true));
    let (mut observer, stop) = (None, Arc::new(AtomicBool::new(false)));
    let mut input = std::io::stdin().lines();
    while let Some(Ok(line)) = input.next() {
        let words: Vec<&str> = line.split(' ').collect();
        autoreleasepool(|_| match words[0] {
            "read" => {
                let (c, t) = (cpu(), clock());
                s.read();
                let (t, c) = (clock() - t, cpu() - c);
                println!("{t} {c} {:016x} {} {}", fnv(&s.lines), s.lines.len(), s.known());
            }
            "loop" => {
                let t = clock();
                for _ in 0..words[1].parse().unwrap() { autoreleasepool(|_| s.read()) }
                println!("{}", clock() - t);
            }
            // Bytes the allocator has given out and not got back.
            "heap" => println!("{}", live()),
            "text" => { s.read(); println!("{}\n.", s.lines.join("\n")) }
            "wake" => { act::set(&s.app, "AXEnhancedUserInterface", CFBoolean::new(true)); println!("ok") }
            "contact" => {
                let o = observer.get_or_insert_with(|| { let o = act::Observer::new(pid); assert!(o.add(&s.app, "AXValueChanged")); o });
                println!("{}", act::contact(&mut s, o, words[1]));
            }
            #[cfg(not(feature = "raw"))]
            "cost" => cost(&s, words[1].parse().unwrap()),
            "set" => { s.read(); println!("{}", act::fill(&s, words[1])) }
            // listen <app|each> <busy|idle> <names>; the next line stops it.
            "listen" => {
                let (each, names, stop) = (words[1] == "each", words[3].to_string(), stop.clone());
                if words[2] == "busy" { std::thread::spawn(move || { let mut s = Session::new(pid); loop { autoreleasepool(|_| s.read()) } }); }
                let listener = std::thread::spawn({ let stop = stop.clone(); move || act::listen(pid, each, &names, &stop) });
                input.next();
                stop.store(true, Ordering::Relaxed);
                listener.join().unwrap();
            }
            other => panic!("unknown command {other}"),
        });
    }
}

/// What each question costs, for each sort of thing in the window. Prints: set, role, how many, nanoseconds.
#[cfg(not(feature = "raw"))]
fn cost(s: &Session, seed: u64) {
    use ax::{El, Names};
    const ALL: [&str; 10] = ["AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXEnabled", "AXSelected", "AXPlaceholderValue", "AXHelp", "AXChildren"];
    let (mut found, mut next): (Vec<(String, El)>, Vec<El>) = (Vec::new(), s.windows());
    while let Some(el) = next.pop() {
        let role = el.string("AXRole");
        let rows = if role == "AXTable" || role == "AXOutline" { el.elements("AXRows") } else { Vec::new() };
        next.extend(if rows.is_empty() { el.elements("AXChildren") } else { rows });
        found.push((role, el));
        if found.len() == 3000 { break }
    }
    let without = |gone: &[&str]| ALL.iter().copied().filter(|a| !gone.contains(a)).collect::<Vec<_>>();
    let mut sets: Vec<(String, Vec<&'static str>)> = ALL.iter().map(|a| (a.to_string(), vec![*a])).collect();
    sets.push(("all".into(), ALL.to_vec()));
    sets.push(("all again".into(), ALL.to_vec()));
    sets.push(("no children".into(), without(&["AXChildren"])));
    sets.push(("no help".into(), without(&["AXHelp"])));
    sets.push(("role value".into(), vec!["AXRole", "AXValue"]));
    sets.push(("role children".into(), vec!["AXRole", "AXChildren"]));
    sets.push(("role subrole value children".into(), vec!["AXRole", "AXSubrole", "AXValue", "AXChildren"]));
    // Another order each time, since the app slows down as it is asked.
    let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in (1..sets.len()).rev() { r ^= r << 13; r ^= r >> 7; r ^= r << 17; sets.swap(i, (r % (i as u64 + 1)) as usize) }
    for (name, set) in sets {
        let (names, mut by) = (Names::new(&set), std::collections::BTreeMap::<&str, (u32, u64)>::new());
        for (role, el) in &found {
            let t = clock();
            el.probe(&names);
            let e = by.entry(role).or_default();
            *e = (e.0 + 1, e.1 + clock() - t);
        }
        for (role, (n, ns)) in by { println!("{name}\t{role}\t{n}\t{ns}") }
    }
    println!(".");
}
