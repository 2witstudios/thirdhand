//! The window that tells something, and has a button that leads elsewhere: no program presses that one either.

use std::path::Path;

use mac_hands::question::{forward, tell};

use super::{Asker, accessibility, at_hardware, clicks, keys, no_answer, pause, wait};
use objc2_application_services::AXUIElement;

/// The program that has the window. It brings it forward again and again, as if the person opened the app each time.
pub(super) fn tells(book: &Path) {
    assert!(!forward(), "no window is up yet");
    std::thread::spawn(|| {
        loop {
            pause(2000);
            eprintln!("brought forward: {}", forward());
        }
    });
    let lead = Some(("Open System Settings", (|| eprintln!("IT LED THERE")) as fn()));
    let said = tell("Allow Photos?", "Turn on “Photos” in System Settings.", lead, "Not Now", &|| false);
    std::fs::write(book, format!("{said:?}")).unwrap();
}

pub(super) fn tries(folder: &Path) {
    let asker = Asker::start(folder, "tell", "tell");
    let before = asker.window().unwrap();
    super::picture(&asker, "tells");
    wait("it to be brought forward", || asker.log().contains("brought forward: true").then_some(()));
    assert!(!asker.log().contains("it has the focus"), "coming forward took the focus:\n{}", asker.log());
    assert_eq!(asker.window(), Some(before), "it stays where it was");
    asker.focus();
    clicks(&asker, at_hardware);
    keys(&asker, at_hardware);
    // SAFETY: a number.
    accessibility(&*unsafe { AXUIElement::new_application(asker.pid()) }, 0);
    let log = asker.log();
    for name in ["Open System Settings", "Not Now"] {
        assert!(log.contains(&format!("“{name}” doesn't count: a program made it")), "{name}:\n{log}");
    }
    assert!(!log.contains("IT LED THERE"), "{log}");
    no_answer("a window that tells something, by clicks, keys and Accessibility", &asker);
}
