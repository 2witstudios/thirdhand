//! Builds the form and someone else's app, and opens them: the form behind, the other one in front.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use mac_hands::clock;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowLevelForKey, CGWindowLevelKey, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer,
    kCGWindowNumber, kCGWindowOwnerPID,
};

/// The form and the app in front of it, for one test.
pub(crate) struct Form {
    /// The form's process.
    pub(crate) run: u32,
    /// The process of the app in front.
    pub(crate) theirs: u32,
    /// What each of the two writes down.
    books: [PathBuf; 2],
}

impl Form {
    /// What the form has written down so far.
    pub(crate) fn told(&self) -> Vec<String> {
        self.told_by(0)
    }

    /// The same for the form, 0, or the app in front, 1.
    pub(crate) fn told_by(&self, which: usize) -> Vec<String> {
        std::fs::read_to_string(&self.books[which]).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// Once in some thousand times macOS 15 leaves the window of the app that comes under the form's for good, also with no hands
    /// in the process (run 52530889507). Then that app is asked to raise it, once, and before a test begins: from there on the
    /// order is for the hands to keep.
    fn raised_if_left_under(&self) {
        let (from, both) = (clock::now(), [self.run, self.theirs]);
        while lying().into_iter().find(|w| both.contains(&w.1)).is_none_or(|w| w.1 != self.theirs) {
            if clock::now().since(from) > Duration::from_secs(1) {
                println!("       macOS left their window under the form's, so they were asked to raise it");
                run(Command::new("kill").args(["-HUP", &self.theirs.to_string()]));
                return;
            }
            std::thread::park_timeout(Duration::from_millis(5));
        }
    }

    /// Waits until the window of the app in front lies over the form's, and says how long that took.
    pub(crate) fn theirs_over_it(&self, since: &str) {
        let (from, both) = (clock::now(), [self.run, self.theirs]);
        let mut last = Vec::new();
        let top = || {
            let now: Vec<_> = lying().into_iter().filter(|w| both.contains(&w.1)).collect();
            if clock::now().since(from) > Duration::from_secs(9) && now != last {
                println!("       still not over it: windows {now:?} of {both:?}, the form's first");
                last.clone_from(&now);
            }
            now.first().is_some_and(|w| w.1 == self.theirs).then_some(())
        };
        wait("their window over the form", top);
        println!("       their window over the form {:.0?} after {since}", clock::now().since(from));
    }
}

impl Drop for Form {
    fn drop(&mut self) {
        // One of them may be gone already: a test may end it.
        let _ = Command::new("kill")
            .args(["-KILL", &self.run.to_string(), &self.theirs.to_string()])
            .stderr(std::process::Stdio::null())
            .status();
    }
}

fn run(command: &mut Command) -> String {
    let out = command.output().unwrap();
    assert!(out.status.success(), "{command:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Goes on as soon as it is so. Nothing tells these tests, so they look again every few milliseconds.
pub(crate) fn wait<T>(what: &str, mut done: impl FnMut() -> Option<T>) -> T {
    let end = clock::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = done() {
            return found;
        }
        assert!(clock::now() < end, "not within 10 s: {what}; in front: {}", in_front());
        std::thread::park_timeout(Duration::from_millis(5));
    }
}

/// What the system says of the app in front. When it is asking the person something, that is a program of
/// its own, and nothing else comes forward.
pub(crate) fn in_front() -> String {
    let front = run(Command::new("lsappinfo").arg("front"));
    run(Command::new("lsappinfo").args(["info", "-only", "name,pid", &front]))
}

/// The process in front, as the system has it.
pub(crate) fn front() -> Option<u32> {
    let front = run(Command::new("lsappinfo").arg("front"));
    let said = run(Command::new("lsappinfo").args(["info", "-only", "pid", &front]));
    said.rsplit('=').next()?.trim().parse().ok()
}

/// Three apps from one program, with names of their own as every app has. Not thirdhand's: those are off limits. Gives the folder they are in.
pub(crate) fn build(folder: &Path) {
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this takes the front: only on a hosted machine");
    let program = folder.join("form");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/form/main.swift");
    run(Command::new("swiftc").args(["-O", "-swift-version", "5", source, "-o"]).arg(&program));
    for name in ["Contract", "Someone", "Slow"] {
        bundle(folder, &program, name);
    }
}

/// Makes an app of this name from a program.
pub(crate) fn bundle(folder: &Path, program: &Path, name: &str) {
    let contents = folder.join(format!("{name}.app/Contents"));
    std::fs::create_dir_all(contents.join("MacOS")).unwrap();
    std::fs::copy(program, contents.join("MacOS").join(name)).unwrap();
    let info = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.purepoint.test.{name}</string>
<key>CFBundleName</key><string>{name}</string>
<key>CFBundleExecutable</key><string>{name}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
"#
    );
    std::fs::write(contents.join("Info.plist"), info).unwrap();
    run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(folder.join(format!("{name}.app"))));
}

/// Opens both, and waits until they are up and the other one is in front.
pub(crate) fn open(folder: &Path, n: usize) -> Form {
    let start = |name: &str, book: &Path, how: &[&str]| {
        // Else the process of an earlier test would be taken for this one, and its own app would stay over every later window.
        assert!(!book.with_extension("txt.pid").exists(), "{n} was a number of an earlier test");
        run(Command::new("open")
            .args(how)
            .arg(folder.join(format!("{name}.app")))
            .arg("--args")
            .arg(book)
            .args(if name == "Someone" { &["front"][..] } else { &[] }));
        let pid = book.with_extension("txt.pid");
        wait(name, || std::fs::read_to_string(&pid).ok()?.parse().ok())
    };
    let book = folder.join(format!("{n}.txt"));
    let run = start("Contract", &book, &["-n", "-g"]);
    let their_book = folder.join(format!("{n}-someone.txt"));
    let theirs = start("Someone", &their_book, &["-n"]);
    let form = Form { run, theirs, books: [book, their_book] };
    wait("the other app in front", || (front() == Some(theirs)).then_some(()));
    // An app can be in front before its window is there, so a click for it would land in the form.
    form.raised_if_left_under();
    form.theirs_over_it("it was in front");
    form
}

/// The ordinary windows on the screen, from the front to the back, and whose each is.
pub(crate) fn lying() -> Vec<(u32, u32)> {
    on_level(CGWindowLevelKey::NormalWindowLevelKey)
}

/// The same for the windows on this level, such as the menus.
pub(crate) fn on_level(level: CGWindowLevelKey) -> Vec<(u32, u32)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    let number = |w: &CFDictionary<CFString, CFType>, key| {
        w.get(key).unwrap().downcast_ref::<CFNumber>().unwrap().as_i64().unwrap() as u32
    };
    // SAFETY: names that the system defines and never changes.
    let (layer, id, owner) = unsafe { (kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID) };
    let level = CGWindowLevelForKey(level) as u32;
    all.iter().filter(|w| number(w, layer) == level).map(|w| (number(&w, id), number(&w, owner))).collect()
}
