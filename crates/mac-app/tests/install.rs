//! `app/mac/install.sh`, as people run it: read from a pipe. Its folder is made up, and so is every program that would reach the
//! network, open something or say which macOS this is.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "a test may stop where it is")]

use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SCRIPT: &str = include_str!("../../../app/mac/install.sh");
const APP: &str = "Applications/thirdhand.app";

struct Mac(PathBuf);

impl Drop for Mac {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(self.0.join("Applications"), PermissionsExt::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn program(at: &Path, does: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, format!("#!/bin/sh\n{does}\n")).unwrap();
    std::fs::set_permissions(at, PermissionsExt::from_mode(0o755)).unwrap();
}

impl Mac {
    /// Everything on it works, and the download is a small app.
    fn new(name: &str) -> Mac {
        let mac = Mac(std::env::temp_dir().join(format!("thirdhand-install-{}-{name}", std::process::id())));
        let _ = std::fs::remove_dir_all(&mac.0);
        std::fs::create_dir_all(mac.0.join("Applications")).unwrap();
        mac.has("sw_vers", "echo 15.8.3");
        mac.has("codesign", "exit 0");
        mac.has("open", "exit 0");
        mac.has("curl", &format!("while [ $1 != -o ]; do shift; done; cp {}/zip \"$2\"", mac.0.display()));
        let app = mac.0.join("made/thirdhand.app");
        mac.does(&app, "echo \"claude mcp add thirdhand ($1)\"");
        mac.packs();
        mac
    }

    /// What thirdhand in the download does, and that it was started.
    fn does(&self, app: &Path, does: &str) {
        let notes = format!("echo thirdhand $1 >> {}/ran\n{does}", self.0.display());
        program(&app.join("Contents/MacOS/thirdhand"), &notes);
    }

    /// One of its programs, which also notes what it was started with.
    fn has(&self, name: &str, does: &str) {
        let notes = format!("echo {name} \"$@\" >> {}/ran\n{does}", self.0.display());
        program(&self.0.join("bin").join(name), &notes);
    }

    fn packs(&self) {
        let made = ["-c", "-k", "--keepParent"].map(str::to_owned).into_iter();
        let made = made.chain(["made/thirdhand.app", "zip"].map(|p| self.0.join(p).display().to_string()));
        assert!(Command::new("/usr/bin/ditto").args(made).status().unwrap().success());
    }

    /// The script with this Mac's folder and programs, all but the `real` ones.
    fn script(&self, team: &str, real: &[&str]) -> String {
        let mut script = SCRIPT.replace("\nTEAM=\n", &format!("\nTEAM={team}\n"));
        script = script.replace("=/Applications/", &format!("={}/Applications/", self.0.display()));
        for name in ["sw_vers", "codesign", "open", "curl"] {
            let there = format!("/usr/bin/{name}");
            assert!(script.contains(&there), "{name}");
            if !real.contains(&name) {
                script = script.replace(&there, &self.0.join("bin").join(name).display().to_string());
            }
        }
        assert!(!script.contains("=/Applications"), "it would change this computer");
        script
    }

    /// Whether it worked, and what it said.
    fn runs(&self, script: &str) -> (bool, String) {
        let mut sh = Command::new("/bin/sh");
        let sh = sh.env_clear().env("HOME", &self.0).stdin(Stdio::piped());
        let mut sh = sh.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        // It may have ended before it read all.
        let _ = sh.stdin.take().unwrap().write_all(script.as_bytes());
        let done = sh.wait_with_output().unwrap();
        let said = [done.stdout, done.stderr].concat();
        (done.status.success(), String::from_utf8(said).unwrap())
    }

    fn ran(&self) -> String {
        std::fs::read_to_string(self.0.join("ran")).unwrap_or_default()
    }

    /// What is in Applications, also what is hidden.
    fn holds(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.0.join("Applications")).unwrap();
        all.map(|one| one.unwrap().file_name().into_string().unwrap()).collect()
    }

    /// It fails with these words, and nothing is left of it. Nothing was opened either.
    fn refuses(&self, script: &str, why: &str) {
        let (worked, said) = self.runs(script);
        assert!(!worked && said.contains(&format!("Third Hand isn't installed: {why}")), "{said}");
        assert!(self.holds().is_empty(), "{:?}", self.holds());
        assert!(!self.ran().contains("open"), "{}", self.ran());
    }
}

#[test]
fn it_puts_the_app_there_and_shows_it() {
    let mac = Mac::new("good");
    let (worked, said) = mac.runs(&mac.script("ABCDE12345", &[]));
    assert!(worked, "{said}");
    assert!(said.contains("To give it to Claude Code: claude mcp add thirdhand (install)"), "{said}");
    assert_eq!(mac.holds(), ["thirdhand.app"]);
    let ran = mac.ran();
    assert!(
        ran.contains("releases/latest/download/thirdhand-mac.zip") && ran.contains("--proto =https"),
        "{ran}"
    );
    assert!(ran.contains("leaf[subject.OU] = \"ABCDE12345\"") && ran.contains("and notarized"), "{ran}");
    // One that still runs is ended first.
    let last = format!("thirdhand quit\nthirdhand install\nopen {}\n", mac.0.join(APP).display());
    assert!(ran.ends_with(&last), "{ran}");
}

#[test]
fn what_isnt_ours_never_gets_there() {
    let mac = Mac::new("theirs");
    // Apple's own check, of an app that nobody signed.
    mac.refuses(&mac.script("ABCDE12345", &["codesign"]), "the download isn't the app that we signed");
    assert!(!mac.ran().contains("thirdhand quit"), "it was started: {}", mac.ran());
    symlink("/etc/hosts", mac.0.join("made/thirdhand.app/Contents/link")).unwrap();
    mac.packs();
    mac.refuses(&mac.script("ABCDE12345", &[]), "the download has a link in it");
    std::fs::write(mac.0.join("zip"), "no archive").unwrap();
    mac.refuses(&mac.script("ABCDE12345", &[]), "the download is broken");
    mac.has("curl", "exit 22");
    mac.refuses(&mac.script("ABCDE12345", &[]), "the download didn't work");
}

#[test]
fn it_says_what_is_missing_before_it_downloads() {
    let mac = Mac::new("missing");
    mac.refuses(&mac.script("", &[]), "there is no release yet");
    mac.has("sw_vers", "echo 14.7");
    mac.refuses(&mac.script("ABCDE12345", &[]), "it needs macOS 15 or later, and this is 14.7");
    mac.has("sw_vers", "echo 27.3");
    std::fs::set_permissions(mac.0.join("Applications"), PermissionsExt::from_mode(0o555)).unwrap();
    mac.refuses(&mac.script("ABCDE12345", &[]), "this account may not change");
    assert!(!mac.ran().contains("curl"), "{}", mac.ran());
}

#[test]
fn an_app_that_is_there_stays_as_it_is() {
    let mac = Mac::new("there");
    // Also a link that leads nowhere.
    for link in [false, true] {
        let at = mac.0.join(APP);
        if link {
            symlink("nowhere", &at).unwrap()
        } else {
            std::fs::write(&at, "theirs").unwrap()
        }
        let (worked, said) = mac.runs(&mac.script("ABCDE12345", &[]));
        assert!(worked && said.contains("thirdhand update"), "{said}");
        assert!(!mac.ran().contains("curl") && mac.holds() == ["thirdhand.app"], "{}", mac.ran());
        std::fs::remove_file(&at).unwrap();
    }
}

#[test]
fn what_goes_wrong_with_the_app_itself_is_said() {
    let mac = Mac::new("start");
    let app = mac.0.join("made/thirdhand.app");
    mac.does(&app, "[ $1 != quit ]");
    mac.packs();
    mac.refuses(&mac.script("ABCDE12345", &[]), "another one still runs");
    mac.does(&app, "[ $1 = quit ] || { echo 'allow it' >&2; exit 1; }");
    mac.packs();
    let (worked, said) = mac.runs(&mac.script("ABCDE12345", &[]));
    assert!(!worked && said.contains("allow it") && said.contains("but macOS doesn't start it"), "{said}");
    assert!(!mac.ran().contains("open"), "{}", mac.ran());
}

/// A connection can end anywhere, and a shell does what it has read so far.
#[test]
fn half_of_the_script_does_nothing() {
    let mac = Mac::new("half");
    let script = mac.script("ABCDE12345", &[]);
    let whole = script.trim_end().len();
    for end in (0..whole).step_by(97).chain([whole - 1]) {
        mac.runs(&script[..end]);
    }
    assert!(mac.ran().is_empty() && mac.holds().is_empty(), "{} {:?}", mac.ran(), mac.holds());
}
