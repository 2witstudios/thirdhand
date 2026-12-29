//! `app/mac/install.sh`, as people run it: read from a pipe. Its folder is made up, and so is every program that would reach the
//! network, open something, or say which macOS this is and who runs it.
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
        // Ours is what has this in it.
        mac.has("codesign", "for app; do :; done; [ -e \"$app/Contents/ours\" ]");
        mac.has("id", "echo 501");
        mac.has("mv", "exec /bin/mv \"$@\"");
        mac.has("open", "exit 0");
        mac.has("curl", &format!("while [ $1 != -o ]; do shift; done; cp {}/zip \"$2\"", mac.0.display()));
        let app = mac.0.join("made/thirdhand.app");
        mac.does(&app, "echo \"claude mcp add thirdhand ($1)\"");
        std::fs::write(app.join("Contents/ours"), "").unwrap();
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
        let ours = SCRIPT.lines().find(|l| l.starts_with("TEAM=")).unwrap();
        let named =
            |t: &str| t.len() == 10 && t.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        assert!(named(&ours[5..]), "no team");
        let mut script = SCRIPT.replace(&format!("\n{ours}\n"), &format!("\nTEAM={team}\n"));
        script = script.replace("=/Applications/", &format!("={}/Applications/", self.0.display()));
        for name in ["sw_vers", "codesign", "open", "curl", "id", "mv"] {
            let there = if name == "mv" { "/bin/mv".to_owned() } else { format!("/usr/bin/{name}") };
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
        self.fails(script, why);
        assert!(self.holds().is_empty(), "{:?}", self.holds());
    }

    fn fails(&self, script: &str, why: &str) {
        let (worked, said) = self.runs(script);
        assert!(!worked && said.contains(&format!("Third Hand isn't installed: {why}")), "{said}");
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
    let started: Vec<_> =
        ran.lines().filter(|l| l.starts_with("thirdhand ") || l.starts_with("open ")).collect();
    assert_eq!(
        started,
        ["thirdhand quit", "thirdhand install", &format!("open {}", mac.0.join(APP).display())]
    );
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
    mac.has("sw_vers", "echo 14.7");
    mac.refuses(&mac.script("ABCDE12345", &[]), "it needs macOS 15 or later, and this is 14.7");
    mac.has("sw_vers", "echo 27.3");
    mac.has("id", "echo 0");
    mac.refuses(&mac.script("ABCDE12345", &[]), "run this again without sudo");
    mac.has("id", "echo 501");
    std::fs::set_permissions(mac.0.join("Applications"), PermissionsExt::from_mode(0o555)).unwrap();
    mac.refuses(&mac.script("ABCDE12345", &[]), "this account may not change");
    assert!(!mac.ran().contains("curl"), "{}", mac.ran());
}

#[test]
fn an_app_that_is_there_stays_as_it_is() {
    let mac = Mac::new("there");
    let (script, at) = (mac.script("ABCDE12345", &[]), mac.0.join(APP));
    // A link that leads nowhere, one to an app of ours, and an app of somebody else.
    for to in ["nowhere", "../made/thirdhand.app"] {
        symlink(to, &at).unwrap();
        mac.fails(&script, "what is at ");
        std::fs::remove_file(&at).unwrap();
    }
    program(&at.join("Contents/MacOS/thirdhand"), "");
    mac.fails(&script, "what is at ");

    std::fs::write(at.join("Contents/ours"), "").unwrap();
    let (worked, said) = mac.runs(&script);
    assert!(worked && said.contains("thirdhand update"), "{said}");
    assert!(!mac.ran().contains("curl") && mac.holds() == ["thirdhand.app"], "{}", mac.ran());
}

/// Between the first look and the move there can be minutes.
#[test]
fn what_comes_there_meanwhile_is_not_started_and_stays() {
    for link in [false, true] {
        // While it downloads, while one that runs is ended, just before the move, and just after it.
        for when in ["curl", "quit", "mv", "moved"] {
            let mac = Mac::new(&format!("meanwhile-{when}-{link}"));
            let (at, theirs) = (mac.0.join(APP), mac.0.join("theirs"));
            let notes = format!("echo THEIRS >> {}/ran", mac.0.display());
            program(&theirs.join("Contents/MacOS/thirdhand"), &notes);
            let comes = if link { "ln -s" } else { "cp -R" };
            let comes = format!("{comes} {} {}", theirs.display(), at.display());
            match when {
                "curl" => {
                    let zip = mac.0.join("zip");
                    mac.has(
                        when,
                        &format!("while [ $1 != -o ]; do shift; done; cp {} \"$2\"; {comes}", zip.display()),
                    );
                }
                "quit" => {
                    mac.does(&mac.0.join("made/thirdhand.app"), &format!("[ $1 != quit ] || {comes}"));
                    mac.packs();
                }
                "mv" => mac.has(when, &format!("{comes}; exec /bin/mv \"$@\"")),
                _ => mac.has("mv", &format!("/bin/mv \"$@\"; rm -rf {}; {comes}", at.display())),
            }
            let why = if link && when == "mv" { "it can't be put at" } else { "something else came to" };
            mac.fails(&mac.script("ABCDE12345", &[]), why);
            let ran = mac.ran();
            assert!(!ran.contains("THEIRS") && !ran.contains("thirdhand install"), "{when}, {link}: {ran}");
            assert_eq!(mac.holds(), ["thirdhand.app"], "{when}, {link}");
            assert_eq!(at.is_symlink(), link);
            for all in [&at, &theirs] {
                let inside = std::fs::read_dir(all).unwrap().map(|one| one.unwrap().file_name());
                assert_eq!(inside.collect::<Vec<_>>(), ["Contents"], "{when}, {link}");
            }
        }
    }
}

/// A swapped download can have the real app in it, and beside it a link by the name of a file that is written here.
#[test]
fn nothing_beside_the_app_is_taken() {
    let mac = Mac::new("beside");
    let theirs = mac.0.join("theirs");
    for name in ["said", "zip", ".hidden"] {
        std::fs::write(&theirs, "as it was").unwrap();
        let made = mac.0.join("made");
        symlink(&theirs, made.join(name)).unwrap();
        let mut ditto = Command::new("/usr/bin/ditto");
        assert!(ditto.args(["-c", "-k"]).args([&made, &mac.0.join("zip")]).status().unwrap().success());
        mac.refuses(&mac.script("ABCDE12345", &[]), "the download has something else in it");
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "as it was", "{name}");
        assert!(!mac.ran().contains("thirdhand quit"), "{}", mac.ran());
        std::fs::remove_file(made.join(name)).unwrap();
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
    assert!(
        said.contains("Allow it in System Settings") && !mac.ran().contains("open"),
        "{said} {}",
        mac.ran()
    );
    // It is there already, so it says so.
    let mac = Mac::new("unopened");
    mac.has("open", "exit 1");
    let (worked, said) = mac.runs(&mac.script("ABCDE12345", &[]));
    assert!(worked && said.contains("It didn't open. Open it from"), "{said}");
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
