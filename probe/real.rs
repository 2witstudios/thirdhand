//! Real apps that say only in front where their cursor is: one key each time, watched from outside.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::undocumented_unsafe_blocks, clippy::print_stdout, dead_code)]
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

use hands::contract::Stage as _;
use serde_json::json;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

mod person;
mod stage;

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}
fn all() -> Vec<(isize, String)> {
    let (mut last, mut found) = (None, Vec::new());
    while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
        let mut b = [0u16; 200];
        let n = unsafe { GetWindowTextW(next, &mut b) };
        if n > 0 && unsafe { IsWindowVisible(next) }.as_bool() {
            found.push((next.0 as isize, String::from_utf16_lossy(&b[..n as usize])));
        }
        last = Some(next);
    }
    found
}
/// When the app came in front, when it had a control with the focus, and when the front was another's again, all from the
/// moment it came.
fn watch(app: isize) -> (Arc<AtomicBool>, std::thread::JoinHandle<Vec<(f64, Option<f64>)>>) {
    let on = Arc::new(AtomicBool::new(true));
    let goes = Arc::clone(&on);
    let eyes = std::thread::spawn(move || {
        let window = HWND(app as _);
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        let (mut came, mut said, mut lent) = (None::<Instant>, None, Vec::new());
        let ms = |from: Instant| from.elapsed().as_secs_f64() * 1000.0;
        while goes.load(SeqCst) {
            let there = unsafe { GetForegroundWindow() } == window;
            match came {
                None if there => (came, said) = (Some(Instant::now()), None),
                Some(from) if !there => {
                    lent.push((ms(from), said));
                    came = None;
                }
                Some(from) if said.is_none() => {
                    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                    let ok = unsafe { GetGUIThreadInfo(thread, &mut i) }.is_ok();
                    if ok && !i.hwndFocus.is_invalid() {
                        said = Some(ms(from));
                    }
                }
                _ => std::hint::spin_loop(),
            }
        }
        lent
    });
    (on, eyes)
}

#[test]
#[ignore = "opens windows and takes the front"]
fn one_key_in_a_real_app() {
    let folder = stage::folder("real");
    let form = stage::open(&folder, 0, "");
    let someone = person::shown(form.front().unwrap());
    pause(1000);
    let note = folder.join("real-note.txt");
    std::fs::write(&note, "").unwrap();
    for (app, title, start) in [
        ("Notepad", "real-note", vec!["notepad", note.to_str().unwrap()]),
        ("Character Map", "Character Map", vec!["charmap"]),
        ("WordPad", "WordPad", vec!["write"]),
    ] {
        println!("\n=== {app}");
        if let Err(e) = Command::new(start[0]).args(&start[1..]).spawn() {
            println!("not here: {e}");
            continue;
        }
        let end = Instant::now() + Duration::from_secs(20);
        let mut window = None;
        while window.is_none() && Instant::now() < end {
            pause(100);
            window = all().into_iter().find(|(_, name)| name.contains(title)).map(|w| w.0);
        }
        let Some(window) = window else { println!("no window came"); continue };
        pause(2500);
        // The person is in their own app, by a click.
        person::switch_to(someone);
        person::click_in(someone);
        pause(1200);
        let (engine, call) = stage::at_full();
        let run = person::run_of(HWND(window as _)).unwrap();
        let name = {
            use hands::Hands as _;
            form.hands.apps().into_iter().find(|a| a.run == run).map(|a| a.name)
        };
        let Some(name) = name else { println!("it isn't listed"); continue };
        let look = || engine.look(&call, Some(&name), None, None).text;
        let shown = look();
        println!("{name}, class {:?}:\n{}", person::what(HWND(window as _)), shown.chars().take(1500).collect::<String>());
        let field = |text: &str| {
            let line = text.lines().find(|l| ["] textfield", "] textarea", "] field", "] text "].iter().any(|k| l.contains(k)))?.to_owned();
            let from = line.find("[e")? + 1;
            Some((line[from..from + line[from..].find(']')?].to_owned(), line))
        };
        let Some((at, _)) = field(&shown) else { println!("no field"); continue };
        let out = engine.act(&call, &name, &json!([{ "do": "type", "target": at, "text": "abcdefghijklmnopqrstuvwxyz" }])).text;
        println!("typed: {}", out.lines().next().unwrap_or(""));
        // The first can only be done in front. After it the app has the cursor nowhere from behind.
        for n in 0..10 {
            for key in ["ctrl+home", "delete"] {
                pause(300);
                let before = field(&look()).map(|f| f.1);
                let (on, eyes) = watch(window);
                let from = Instant::now();
                let out = engine.act(&call, &name, &json!([{ "do": "press", "target": key }])).text;
                let took = from.elapsed().as_millis();
                pause(150);
                on.store(false, SeqCst);
                let lent = eyes.join().unwrap();
                let after = field(&look()).map(|f| f.1);
                let back = unsafe { GetForegroundWindow() } == someone;
                println!("key {n} {key}: changed {}, (lent ms, cursor said after ms) {lent:.1?}, call {took} ms, theirs in front again {back}: {}", before != after, out.lines().nth(1).unwrap_or(""));
            }
        }
        println!("at the end: {:?}", field(&look()).map(|f| f.1));
    }
}
