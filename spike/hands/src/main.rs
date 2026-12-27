//! The finished hands, spoken to like the other readers: commands on stdin, one a line.
use engine::{Hands, Scope, Trouble, View};
use mac_hands::{Mac, clock, front};
use std::time::Duration;

fn main() {
    let main = objc2::MainThreadMarker::new().unwrap();
    let pid = std::env::args().nth(1).expect("a process ID");
    front::watch(main);
    std::thread::spawn(move || {
        let done = std::panic::catch_unwind(|| serve(&pid));
        std::process::exit(i32::from(done.is_err()));
    });
    front::turn(main);
}

fn serve(pid: &str) {
    let mac = Mac::default();
    let app = mac.find(pid).expect("the app");
    // Longer than the hands are ever given, so that a slow read is timed and not cut.
    let read = |scope| -> (u128, View) {
        let began = clock::now();
        loop {
            let from = clock::now();
            match mac.read(&app, scope, from + Duration::from_secs(10)) {
                Ok(view) => return (clock::now().since(from).as_nanos(), view),
                // A browser that was just asked for its pages has none yet.
                Err(Trouble::Hung) if from.since(began) < Duration::from_secs(15) => {}
                Err(why) => panic!("{why:?}"),
            }
        }
    };
    for line in std::io::stdin().lines() {
        match line.unwrap().as_str() {
            "read" => { let (ns, v) = read(Scope::Whole); println!("{ns} 0 0 {} {}", v.controls.len(), v.cut) }
            "near" => { let (ns, v) = read(Scope::Visible); println!("{ns} 0 0 {} {}", v.controls.len(), v.cut) }
            "text" => { for c in &read(Scope::Whole).1.controls { println!("{}{}", " ".repeat(c.depth.into()), c.line()) } println!(".") }
            other => panic!("unknown command {other}"),
        }
    }
}
