//! The window that tells something, and has a button that leads elsewhere: no program presses that one either.

use std::path::Path;
use std::time::Duration;

use mac_hands::clock;
use mac_hands::question::{awaited, forward, is_up, tell};

use super::{Asker, accessibility, at_hardware, clicks, keys, no_answer, pause, wait};
use objc2_application_services::AXUIElement;

/// What the program with that name does, if it is one of these.
pub(super) fn program(how: &str) -> Option<fn(&Path)> {
    match how {
        "tell" => Some(tells),
        "two" => Some(gives_way),
        _ => None,
    }
}

/// The program that has the window. It brings it forward again and again, as if the person opened the app each time.
fn tells(book: &Path) {
    assert!(!forward(), "no window is up yet");
    std::thread::spawn(|| {
        loop {
            pause(2000);
            eprintln!("brought forward: {}", forward());
        }
    });
    let lead = Some(("Open System Settings", (|| eprintln!("IT LED THERE")) as fn()));
    let said = tell(
        "Allow Photos?",
        "Turn on “Photos” in System Settings.",
        lead,
        Some("Let agents go on"),
        "Not Now",
        false,
        &|| false,
    );
    std::fs::write(book, format!("{said:?}")).unwrap();
}

/// The program that has two of them. The first gives way as soon as the second waits, and comes back after it.
fn gives_way(book: &Path) {
    std::thread::spawn(|| {
        pause(3000);
        let since = std::cell::Cell::new(None);
        let over = || {
            eprintln!("the second: up {}", is_up());
            if is_up() && since.get().is_none() {
                since.set(Some(clock::now()));
            }
            since.get().is_some_and(|up| clock::now().since(up) > Duration::from_secs(2))
        };
        tell("The second", "It waited.", None, None, "Not Now", false, &over);
    });
    let over = || {
        eprintln!("the first: up {}", is_up());
        awaited()
    };
    let said = tell("The first", "It gives way.", None, None, "Not Now", false, &over);
    std::fs::write(book, format!("{said:?}")).unwrap();
    let back = || {
        eprintln!("the first again: up {}", is_up());
        false
    };
    tell("The first", "It is back.", None, None, "Not Now", true, &back);
}

/// One that is up hears that another waits, and has its turn again after that one.
fn one_gives_way(folder: &Path) {
    let asker = Asker::start(folder, "gives way", "two");
    let first = asker.window().unwrap();
    assert!(!asker.log().contains("the second"), "it was too late to see the first:\n{}", asker.log());
    let said = wait("the first to give way", || asker.said().filter(|s| !s.is_empty()));
    assert_eq!(said, "Nothing");
    let says = |what: &'static str| wait(what, || asker.log().contains(what).then_some(()));
    says("the second: up true");
    // It is up for the program before macOS lists it.
    let up = clock::now();
    let second = wait("the second in macOS's list", || asker.window().filter(|w| w.0 != first.0));
    println!("       macOS lists the window {:?} after the program says it is up", clock::now().since(up));
    assert!(asker.log().contains("the second: up false"), "{}", asker.log());
    assert!(!asker.log().contains("the first again: up true"), "it didn't wait:\n{}", asker.log());
    says("the first again: up true");
    wait("the first to be back", || (asker.window()?.0 != second.0).then_some(()));
    let quiet = |yes: bool| asker.log().matches(&format!("quiet: {yes}")).count();
    assert_eq!(
        (quiet(false), quiet(true)),
        (2, 1),
        "only the one that comes back is quiet:\n{}",
        asker.log()
    );
    println!("ok     a window hears that another waits, and gives way to it, and comes back after it");
}

pub(super) fn tries(folder: &Path) {
    one_gives_way(folder);
    let asker = Asker::start(folder, "tell", "tell");
    let before = asker.window().unwrap();
    super::picture(&asker, "tells");
    // It says that before the main thread has done it.
    let both = ["brought forward: true", "question: put forward"];
    wait("it to be brought forward", || both.iter().all(|w| asker.log().contains(w)).then_some(()));
    assert!(!asker.log().contains("it has the focus"), "coming forward took the focus:\n{}", asker.log());
    assert_eq!(asker.window(), Some(before), "it stays where it was");
    asker.focus();
    // Again and again, as a program can. While they are in it nothing begins anew.
    let count = |what: &str| asker.log().matches(what).count();
    let (put, brought) = (count("question: put forward"), count("brought forward: true"));
    assert!(put > 0, "{}", asker.log());
    wait("it to be brought forward twice more", || {
        (count("brought forward: true") >= brought + 2).then_some(())
    });
    pause(200);
    assert_eq!(count("question: put forward"), put, "{}", asker.log());
    clicks(&asker, at_hardware);
    keys(&asker, at_hardware);
    // SAFETY: a number.
    accessibility(&*unsafe { AXUIElement::new_application(asker.pid()) }, 0);
    for name in ["Open System Settings", "Let agents go on", "Not Now"] {
        let refused = format!("“{name}” doesn't count: a program made it");
        wait(&refused, || asker.log().contains(&refused).then_some(()));
    }
    // What it leads to happens on a thread of its own.
    pause(200);
    let log = asker.log();
    assert!(!log.contains("IT LED THERE"), "{log}");
    no_answer("a window that tells something, by clicks, keys and Accessibility", &asker);
}
