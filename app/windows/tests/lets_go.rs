//! What the thirdhand that stays holds, and for how long. Whoever reads what a program says waits until nothing holds the other end. An installer that starts the thirdhand that stays
//! would never seem to end if that one held it too. Nothing here opens a window or presses a key.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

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

/// Whoever updates it takes its file away right after this.
#[test]
fn once_it_has_quit_its_file_is_free() {
    let folder = std::env::temp_dir().join(format!("thirdhand-quit-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for turn in 0..5 {
        let exe = folder.join(format!("thirdhand{turn}.exe"));
        std::fs::copy(THIRDHAND, &exe).unwrap();
        for want in ["status", "quit"] {
            assert!(
                Command::new(&exe).arg(want).output().unwrap().status.success(),
                "{want}: it needs a desktop"
            );
        }
        std::fs::remove_file(&exe).unwrap();
    }
    std::fs::remove_dir(&folder).unwrap();
}

/// The name from before, for a program that lies here.
fn former(exe: &std::path::Path) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let who = Command::new("whoami").args(["/user", "/fo", "csv", "/nh"]).output().unwrap().stdout;
    let who = String::from_utf8_lossy(&who).trim().rsplit('"').nth(1).unwrap().to_owned();
    let mut place = DefaultHasher::new();
    exe.to_string_lossy().to_lowercase().hash(&mut place);
    format!("thirdhand-{who}-{:016x}", place.finish())
}

/// An agent of the older version waits 5 s for whoever has that name.
#[test]
fn the_name_from_before_is_taken_as_soon_as_it_is_free() {
    let folder = std::env::temp_dir().join(format!("thirdhand-former-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let exe = folder.join("thirdhand.exe");
    std::fs::copy(THIRDHAND, &exe).unwrap();
    // The folder may be known by a short name, and the one that stays goes by the whole one.
    let name = former(&windows_hands::programs::resolved(&exe).unwrap());
    // One that is ending: it still has the name, and nobody can talk to it any more.
    let holds = format!(
        "$p = [IO.Pipes.NamedPipeServerStream]::new('{name}', 'Out'); 'held'; [void][Console]::In.ReadLine()"
    );
    let mut old = Command::new("powershell");
    old.args(["-NoProfile", "-Command", &holds]).stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut old = old.spawn().unwrap();
    old.stdout.as_mut().unwrap().read_exact(&mut [0; 4]).unwrap();
    assert!(Command::new(&exe).arg("status").output().unwrap().status.success(), "it needs a desktop");
    std::thread::sleep(Duration::from_secs(1));
    drop(old.stdin.take());
    old.wait().unwrap();
    let free = Instant::now();
    let there =
        || std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\{name}")).is_ok();
    while !there() && free.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(25));
    }
    let after = free.elapsed();
    let _ = Command::new(&exe).arg("quit").output();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(after < Duration::from_secs(4), "{after:?}");
}
