//! Programs that are signed in different ways, and which of them pass. No window, and nothing is left behind.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::ffi::{c_int, c_uint};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use mac_app::signature::{Token, Wanted, own_team, process};

unsafe extern "C" {
    static mach_task_self_: c_uint;
    fn task_name_for_pid(own: c_uint, pid: c_int, task: *mut c_uint) -> c_int;
    fn task_info(task: c_uint, flavor: c_uint, out: *mut u8, count: *mut c_uint) -> c_int;
}

/// Some program that waits until it is killed.
struct Waits(Child, PathBuf);

impl Drop for Waits {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Waits {
    fn token(&self) -> Token {
        let (mut task, mut token, mut count) = (0, [0; 32], 8);
        // SAFETY: TASK_AUDIT_TOKEN is 15, and has 8 numbers of 4 bytes.
        let said = unsafe {
            task_name_for_pid(mach_task_self_, i32::try_from(self.0.id()).unwrap(), &mut task)
                | task_info(task, 15, token.as_mut_ptr(), &mut count)
        };
        assert_eq!(said, 0);
        token
    }
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(program: &str, args: &[&str]) {
    let done = Command::new(program).args(args).stderr(Stdio::piped()).output().unwrap();
    assert!(done.status.success(), "{program}: {}", String::from_utf8_lossy(&done.stderr));
}

impl Folder {
    fn new() -> Folder {
        let folder = std::env::temp_dir().join(format!("thirdhand-signed-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // It says that it runs, so that nobody looks too soon.
        let code = "#include <unistd.h>\nint main(void) { write(1, \"!\", 1); for (;;) pause(); }\n";
        std::fs::write(folder.join("waits.c"), code).unwrap();
        let (from, to) = (folder.join("waits.c"), folder.join("waits"));
        run("cc", &[from.to_str().unwrap(), "-o", to.to_str().unwrap()]);
        Folder(folder)
    }

    /// Signs a copy for nobody, with these options, and starts it.
    fn signed(&self, name: &str, identifier: &str, options: &[&str]) -> Waits {
        let at = self.0.join(name);
        std::fs::copy(self.0.join("waits"), &at).unwrap();
        let all = [&["-f", "-s", "-", "-i", identifier], options, &[at.to_str().unwrap()]].concat();
        run("/usr/bin/codesign", &all);
        start(&at)
    }
}

fn start(at: &Path) -> Waits {
    let mut child = Command::new(at).stdout(Stdio::piped()).spawn().unwrap();
    std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut [0]).unwrap();
    Waits(child, at.to_owned())
}

#[track_caller]
fn refused(waits: &Waits, wanted: &Wanted, why: &str) {
    let said = process(&waits.token(), wanted).unwrap_err();
    assert!(said.contains(why), "{said}");
}

#[test]
fn only_the_program_that_is_wanted_as_it_was_signed_and_closed_to_others() {
    let folder = Folder::new();
    let wanted = Wanted::told("identifier \"org.example.daemon\"").unwrap();
    let hard = ["-o", "runtime"];
    let right = folder.signed("right", "org.example.daemon", &hard);
    assert_eq!(process(&right.token(), &wanted), Ok(()));
    refused(&folder.signed("other", "org.example.other", &hard), &wanted, "isn't the program");
    refused(&folder.signed("soft", "org.example.daemon", &[]), &wanted, "hardened runtime");
    for (i, (right, value, passes)) in [
        ("com.apple.security.get-task-allow", "<true/>", false),
        ("com.apple.security.cs.disable-library-validation", "<true/>", false),
        ("com.apple.security.cs.allow-dyld-environment-variables", "<true/>", false),
        ("com.apple.security.cs.allow-dyld-environment-variables", "<string>x</string>", false),
        ("com.apple.security.get-task-allow", "<false/>", true),
        ("com.apple.security.files.user-selected.read-only", "<true/>", true),
    ]
    .into_iter()
    .enumerate()
    {
        let list = folder.0.join(format!("{i}.plist"));
        let text = format!("<plist version=\"1.0\"><dict><key>{right}</key>{value}</dict></plist>");
        std::fs::write(&list, text).unwrap();
        let options = ["-o", "runtime", "--entitlements", list.to_str().unwrap()];
        let waits = folder.signed(&format!("open{i}"), "org.example.daemon", &options);
        if passes {
            assert_eq!(process(&waits.token(), &wanted), Ok(()), "{right}");
        } else {
            refused(&waits, &wanted, right);
        }
    }
    // Signed for nobody, it is nobody's.
    let team = Wanted::from_team("TEAM123456", "org.example.daemon", "").unwrap();
    refused(&right, &team, "isn't the program");
    // Another program in its place on the disk, while it runs.
    std::fs::remove_file(&right.1).unwrap();
    std::fs::copy(folder.0.join("other"), &right.1).unwrap();
    assert!(process(&right.token(), &wanted).is_err());
    let token = right.token();
    drop(right);
    assert!(process(&token, &wanted).unwrap_err().contains("is gone"));
}

#[test]
fn a_team_and_an_identifier_cant_change_the_sentence_they_stand_in() {
    for (team, identifier) in
        [("", "a.b"), ("TEAM123456", ""), ("T\" or anchor apple or \"", "a.b"), ("TEAM123456", "a\" or true")]
    {
        assert!(Wanted::from_team(team, identifier, "").is_err(), "{team} {identifier}");
    }
    assert!(Wanted::told("nonsense =").is_err());
    let version = "and info [CFBundleShortVersionString] >= \"0.22.0\"";
    assert!(Wanted::from_team("TEAM123456", "a.b-c", version).is_ok());
}

#[test]
fn what_was_built_here_has_no_team() {
    assert_eq!(own_team(), None);
}
