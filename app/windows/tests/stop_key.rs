//! The program itself, on a computer where other apps have the keys that stop agents. Nothing here opens a window or presses a key.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::time::Duration;

use windows_hands::person;

/// The pipe's name goes by the program, so no thirdhand that somebody uses hears of this.
fn thirdhand(want: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_thirdhand")).arg(want).output().unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// What `status` says of the key in a thirdhand that starts now.
fn said() -> String {
    thirdhand("quit");
    let mut serves =
        Command::new(env!("CARGO_BIN_EXE_thirdhand")).args(["serve", "--refuse-all"]).spawn().unwrap();
    // Or `status` starts one of its own.
    std::thread::sleep(Duration::from_secs(2));
    let said = thirdhand("status");
    thirdhand("quit");
    serves.wait().unwrap();
    said
}

/// This process takes the keys as thirdhand does, one with each thread.
#[test]
fn status_says_which_way_to_stop_is_left() {
    std::thread::spawn(|| person::stop_key(|| ()));
    assert_eq!(person::lost_key(), None, "a thirdhand that runs here has the key: quit it first");
    let status = said();
    assert!(status.contains("Press Ctrl+Alt+Shift+Escape to stop agents."), "{status}");
    std::thread::spawn(|| person::stop_key(|| ()));
    std::thread::sleep(Duration::from_millis(500));
    let status = said();
    assert!(status.contains("click thirdhand's icon beside the clock"), "{status}");
}
