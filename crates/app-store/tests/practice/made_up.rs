//! Programs that a test starts get a made-up environment, never the one of whoever runs the tests: a real key could be
//! in it. And what a stand-in finds in its own environment it writes down by name only, never by value.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

/// For a stand-in: the names of its variables, and `SECRET in <name>` where one holds a secret of these tests.
pub(crate) const NAMES: &str = r#"awk 'BEGIN { for (n in ENVIRON) { print n
  if (ENVIRON[n] ~ /BEGIN |eyJ|correct-horse|reviewer-1/) print "SECRET in " n } }'"#;

/// A program with nothing in its environment but a home of its own and the system's folders. Nobody listens where it
/// is sent for the internet, so that no mistake in a test reaches Apple.
pub(crate) fn command(program: impl AsRef<Path>, home: &Path) -> Command {
    let mut run = Command::new(program.as_ref());
    run.env_clear().env("HOME", home).env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    run.env("TMPDIR", std::env::temp_dir());
    through(&mut run, 9);
    run
}

/// The way to the internet goes to this port of this machine.
pub(crate) fn through(run: &mut Command, port: u16) {
    for name in ["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"] {
        run.env(name, format!("http://127.0.0.1:{port}"));
    }
}

#[test]
fn every_program_starts_through_here() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for folder in ["practice", "attack"] {
        for file in std::fs::read_dir(tests.join(folder)).unwrap().flatten().map(|f| f.path()) {
            let text = std::fs::read_to_string(&file).unwrap();
            let own = file.ends_with("made_up.rs");
            assert!(own || !text.contains("Command::new"), "{} starts one itself", file.display());
            // The system's own `curl` is what one of them is about, and it goes to this machine only.
            let curl = file.ends_with("curl.rs") && text.matches("Programs::default").count() == 1;
            assert!(own || curl || !text.contains("Programs::default"), "{} can start Xcode", file.display());
            assert!(own || !text.contains("env >"), "{} writes values down", file.display());
        }
    }
}

/// Whoever runs the tests has at least `CARGO_MANIFEST_DIR` set, and it doesn't get through.
#[test]
fn nothing_of_ours_gets_through() {
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
    let out = command("/bin/sh", Path::new("/nowhere")).args(["-c", NAMES]).output().unwrap();
    let names = String::from_utf8(out.stdout).unwrap();
    // The last ones are the shell's and `awk`'s own.
    let known = ["HOME", "PATH", "TMPDIR", "https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"];
    let theirs = ["PWD", "OLDPWD", "SHLVL", "_", "__CF_USER_TEXT_ENCODING", "AWKPATH", "AWKLIBPATH"];
    assert!(names.lines().any(|n| n == "HOME"), "{names}");
    assert!(names.lines().all(|n| known.contains(&n) || theirs.contains(&n)), "{names}");
    let mut run = command("/bin/sh", Path::new("/nowhere"));
    let out = run.env("ANY", "reviewer-1").args(["-c", NAMES]).output().unwrap();
    assert!(String::from_utf8(out.stdout).unwrap().contains("SECRET in ANY"));
}
