//! Whoever reads what a program says waits until nothing holds the other end. An installer that starts the thirdhand that stays
//! would never seem to end if that one held it too. Nothing here opens a window or presses a key.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The pipe's name goes by the program, so no thirdhand that somebody uses hears of this.
const THIRDHAND: &str = env!("CARGO_BIN_EXE_thirdhand");

fn quit() -> bool {
    Command::new(THIRDHAND).arg("quit").output().unwrap().status.success()
}

/// What the shell says goes to us, and what thirdhand says goes nowhere: so thirdhand has our end without knowing of it.
#[test]
fn the_one_that_stays_holds_nothing_of_the_shell_that_started_it() {
    quit();
    let mut shell = Command::new("cmd");
    shell.raw_arg(format!("/d /s /c \"\"{THIRDHAND}\" status <nul >nul 2>nul && echo started\""));
    let mut shell = shell.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
    let mut reads = shell.stdout.take().unwrap();
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let mut said = String::new();
        reads.read_to_string(&mut said).unwrap();
        tell.send(said)
    });
    assert!(shell.wait().unwrap().success(), "it needs a desktop");
    let said = told.recv_timeout(Duration::from_secs(5));
    assert!(quit());
    assert_eq!(
        said.as_deref().map(str::trim),
        Ok("started"),
        "the one that stays holds what it was never given"
    );
}
