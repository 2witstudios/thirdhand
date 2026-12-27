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
            "tree" => tree(&s, words[1]),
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

/// Reads the whole window one way, twice. Prints each time: nanoseconds, things found, rows' words found, what was wrong.
/// `walk` asks one thing after another. The rest use AXUIElementCopyHierarchy, which macOS doesn't document.
#[cfg(not(feature = "raw"))]
fn tree(s: &Session, how: &str) {
    use ax::{El, Names};
    const ALL: [&str; 10] = ["AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXEnabled", "AXSelected", "AXPlaceholderValue", "AXHelp", "AXChildren"];
    fn down(el: &El, names: &Names, n: &mut (usize, usize)) {
        let Some(e) = el.read(names) else { return };
        n.0 += 1;
        n.1 += usize::from(e.role == "AXStaticText" && !e.value.is_empty());
        let next = if e.role == "AXTable" { el.elements("AXRows") } else { e.children };
        for c in &next { down(c, names, n) }
    }
    let names = Names::new(&ALL);
    let rows = |w: &El| {
        let mut next = vec![w.clone()];
        while let Some(el) = next.pop() {
            if el.string("AXRole") == "AXTable" { return el.elements("AXRows") }
            next.extend(el.elements("AXChildren"));
        }
        Vec::new()
    };
    let Some(w) = s.windows().into_iter().next() else { println!("no window\n."); return };
    let each = if how == "rows" { rows(&w) } else { Vec::new() };
    let mut shown = String::new();
    for _ in 0..2 {
        let (mut n, mut wrong, t) = ((0, 0), String::new(), clock());
        if how == "walk" { down(&w, &names, &mut n) }
        let roots: &[El] = match how { "walk" => &[], "rows" => &each, _ => std::slice::from_ref(&w) };
        let mut found = Vec::new();
        for r in roots {
            match r.hierarchy(&names, how) { Ok(v) => found.push(v), Err(e) => wrong = format!("error {e}") }
        }
        let ns = clock() - t;
        for v in &found {
            let v = ax::described(v);
            n.0 += v.matches("<AXUIElement ").count();
            n.1 += v.matches("AXStaticText").count();
            if shown.len() < 6000 { shown.extend(v.chars().take(6000)) }
        }
        println!("{how}\t{ns}\t{}\t{}\t{wrong}", n.0, n.1);
    }
    for l in shown.lines() { println!("shape\t{l}") }
    println!(".");
}

/// What each question costs, for each sort of thing in the window, and whether its row is in view.
/// Prints: set, place and role, how many, nanoseconds.
#[cfg(not(feature = "raw"))]
fn cost(s: &Session, seed: u64) {
    use ax::{El, Names};
    const ALL: [&str; 10] = ["AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXEnabled", "AXSelected", "AXPlaceholderValue", "AXHelp", "AXChildren"];
    let mut next: Vec<(&str, El)> = s.windows().into_iter().map(|w| ("", w)).collect();
    let mut found: Vec<(String, El)> = Vec::new();
    while let Some((place, el)) = next.pop() {
        let role = el.string("AXRole");
        if role == "AXTable" || role == "AXOutline" {
            let view: std::collections::HashSet<El> = el.elements("AXVisibleRows").into_iter().collect();
            next.extend(el.elements("AXRows").into_iter().map(|r| (if view.contains(&r) { "in view " } else { "hidden " }, r)));
        } else {
            next.extend(el.elements("AXChildren").into_iter().map(|c| (place, c)));
        }
        found.push((format!("{place}{role}"), el));
        if found.len() == 3000 { break }
    }
    // What else such a row could be asked, once.
    if seed == 1 {
        let mut told = std::collections::HashSet::new();
        for (role, el) in &found { if told.insert(role) { for (n, v) in el.about() { println!("about\t{role}\t{n}\t{v}") } } }
    }
    let mut sets: Vec<(&str, Vec<&'static str>)> = vec![
        ("role", vec!["AXRole"]), ("all", ALL.to_vec()), ("role value", vec!["AXRole", "AXValue"]), ("children", vec!["AXChildren"]),
        ("role value children", vec!["AXRole", "AXValue", "AXChildren"]), ("role twice, the second", vec!["AXRole"]),
    ];
    // Another order each time, since the app slows down as it is asked.
    let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in (1..sets.len()).rev() { r ^= r << 13; r ^= r >> 7; r ^= r << 17; sets.swap(i, (r % (i as u64 + 1)) as usize) }
    for (name, set) in sets {
        let (names, mut by) = (Names::new(&set), std::collections::BTreeMap::<&str, (u32, u64)>::new());
        for (role, el) in &found {
            if name.contains("twice") { el.probe(&names) }
            let t = clock();
            el.probe(&names);
            let e = by.entry(role).or_default();
            *e = (e.0 + 1, e.1 + clock() - t);
        }
        for (role, (n, ns)) in by { println!("{name}\t{role}\t{n}\t{ns}") }
    }
    println!(".");
}
