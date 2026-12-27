//! See `loose.rs`.

use std::io::{Read, Write, pipe};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::Command;

pub(crate) fn main() {
    if std::env::args().any(|a| a == "--loose") {
        return loose();
    }
    let test = std::env::current_exe().unwrap();
    // Forged by whoever starts it, so it never cuts itself loose. The last check has to hold then.
    for forged in [false, true] {
        let (from, mut key) = pipe().unwrap();
        key.write_all(b"made up").unwrap();
        drop(key);
        let mut command = Command::new(&test);
        command.args(["--loose", "an argument"]);
        if forged {
            command.env("THIRDHAND_CUT_LOOSE", "1");
        }
        let fd = from.as_raw_fd();
        // SAFETY: both may be called between fork and exec. The second is for when it is number 3 already, and would be
        // shut when the program starts.
        unsafe {
            command.pre_exec(move || {
                let done = libc::dup2(fd, 3) == 3 && libc::fcntl(3, libc::F_SETFD, 0) == 0;
                if done { Ok(()) } else { Err(std::io::Error::last_os_error()) }
            });
        }
        let said = command.output().unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stderr), "");
        let (text, starter) = (String::from_utf8(said.stdout).unwrap(), trusted());
        println!(
            "started by one {} the permission, forged {forged}: {text}",
            if starter { "with" } else { "without" }
        );
        if forged && starter {
            assert_eq!(text, "ended before the key");
        } else {
            assert_eq!(text, "no permission, then the key: made up; an argument");
        }
    }
    let said = Command::new(&test).args(["--loose", "--twice"]).output().unwrap();
    let text = String::from_utf8_lossy(&said.stdout);
    println!("loose already: {text}");
    assert_eq!(text, "started a second time: false", "{}", String::from_utf8_lossy(&said.stderr));
    // As the workspace's checks expect it of a test program.
    println!("test result: ok. 3 passed");
}

/// Whether it was started a second time.
fn again() -> bool {
    std::env::var_os("THIRDHAND_CUT_LOOSE").is_some()
}

/// Whether this process has it.
fn trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }
    // SAFETY: it takes nothing.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// The program that is started.
fn loose() {
    if mac_app::loose::without_permission().is_err() {
        print!("ended before the key");
        return;
    }
    assert!(!trusted());
    if std::env::args().any(|a| a == "--twice") {
        // As one that whoever started it had cut loose already.
        let test = std::env::current_exe().unwrap();
        let mut command = Command::new(test);
        panic!("{}", command.args(["--loose", "again"]).env_remove("THIRDHAND_CUT_LOOSE").exec());
    }
    if std::env::args().any(|a| a == "again") {
        print!("started a second time: {}", again());
        return;
    }
    let mut key = String::new();
    std::fs::File::open("/dev/fd/3").unwrap().read_to_string(&mut key).unwrap();
    print!("no permission, then the key: {key}; {}", std::env::args().next_back().unwrap());
}
