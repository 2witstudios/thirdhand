//! Which apps run, and which one is meant by a name.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use block2::RcBlock;
use engine::hands::App;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSBundle, NSOperationQueue, NSString};

use crate::{clock, kinds, quirks};

/// Has the main thread ask AppKit, which brings up to date what it knows only as that one turns. Nothing if it is busy.
pub(crate) fn by_main<T: Send + 'static>(ask: impl Fn() -> T + Send + 'static) -> Option<T> {
    if MainThreadMarker::new().is_some() {
        return Some(ask());
    }
    let (tell, told) = mpsc::channel();
    let ask = RcBlock::new(move || drop(tell.send(ask())));
    // SAFETY: all that the block holds may go to another thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&ask) };
    told.recv_timeout(quirks::MAIN_THREAD).ok()
}

/// The running apps.
fn running() -> Vec<Retained<NSRunningApplication>> {
    let list = || NSWorkspace::sharedWorkspace().runningApplications().to_vec();
    by_main(list).unwrap_or_else(|| {
        clock::trace("the main thread is busy: the list of apps may be old");
        list()
    })
}

/// When a process began, in seconds and what is left in millionths. Nothing if it can't be known.
pub(crate) type Began = Option<(u64, u64)>;

/// When the process with this number began. One that is ending counts as gone already: it answers nothing any more, and was still
/// there for up to 69 ms after it was killed (macOS 26, run 52218294024).
pub(crate) fn started(pid: i32) -> Began {
    /// `proc_bsdinfo` in `sys/proc_info.h`, of which only the end matters here.
    #[repr(C)]
    struct Info([u32; 30], u64, u64);
    unsafe extern "C" {
        fn proc_pidinfo(pid: i32, what: i32, arg: u64, to: *mut Info, size: i32) -> i32;
    }
    /// `PROC_PIDTBSDINFO`.
    const ABOUT: i32 = 3;
    /// `PROC_FLAG_INEXIT`, in the first number.
    const ENDING: u32 = 4;
    let mut info = Info([0; 30], 0, 0);
    let size = i32::try_from(size_of::<Info>()).ok()?;
    // SAFETY: the place is ours and as large as is said, and any bytes make such numbers.
    let given = unsafe { proc_pidinfo(pid, ABOUT, 0, &raw mut info, size) };
    (given == size && info.0[0] & ENDING == 0).then_some((info.1, info.2))
}

/// The process of the app that runs from this address, as the Dock names it.
pub(crate) fn runs_from(place: &str) -> Option<u64> {
    let is = |app: &&Retained<NSRunningApplication>| {
        app.bundleURL().and_then(|u| u.absoluteString()).is_some_and(|u| u.to_string() == place)
    };
    running().iter().find(is).and_then(|app| u64::try_from(app.processIdentifier()).ok())
}

/// Whether this process is still a running app. For a moment AppKit can know nothing of one that runs (`docs/mac.md`). Then
/// the process itself tells.
pub(crate) fn runs(pid: i32) -> bool {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
    app.map_or_else(|| there(pid), |a| !a.isTerminated())
}

/// Whether there is a process with this number, of which AppKit knows nothing.
fn there(pid: i32) -> bool {
    let there = started(pid).is_some();
    if there {
        clock::trace(&format!("AppKit knows nothing of process {pid}, which runs"));
    }
    there
}

/// Whether the process with this number is the app with this name. Nothing if AppKit doesn't know it.
pub(crate) fn is(pid: i32, key: &str) -> Option<bool> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    Some(text(app.bundleIdentifier()) == key)
}

/// The same of one that nothing is known of yet. The main thread is asked as well before it is said that it isn't there.
pub(crate) fn is_surely(pid: i32, key: &str) -> bool {
    let its = key.to_owned();
    is(pid, key).or_else(|| by_main(move || is(pid, &its)).flatten()) == Some(true)
}

fn text(s: Option<Retained<NSString>>) -> String {
    s.map(|s| s.to_string()).unwrap_or_default()
}

fn path(app: &NSRunningApplication) -> PathBuf {
    app.bundleURL().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string())).unwrap_or_default()
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn describe(app: &NSRunningApplication) -> App {
    let key = text(app.bundleIdentifier());
    App {
        run: app.processIdentifier().try_into().unwrap_or_default(),
        name: text(app.localizedName()),
        kind: kinds::of(&key),
        running: !app.isTerminated(),
        installed: kinds::installed(&path(app)),
        key,
    }
}

/// The running apps that have windows and a place in the Dock.
pub(crate) fn all() -> Vec<App> {
    let regular =
        |a: &&Retained<NSRunningApplication>| a.activationPolicy() == NSApplicationActivationPolicy::Regular;
    running().iter().filter(regular).map(|a| describe(a)).collect()
}

/// The app meant by a name: what the person calls it, what the system does, its file's, or the number of
/// its process, by which two copies are told apart. A running one first.
pub(crate) fn find(name: &str) -> Option<App> {
    let same = |other: &str| !other.is_empty() && other.to_lowercase() == name.to_lowercase();
    let meant = |a: &&Retained<NSRunningApplication>| {
        // A program without windows isn't one an agent can use.
        a.activationPolicy() != NSApplicationActivationPolicy::Prohibited
            && (same(&text(a.localizedName()))
                || same(&text(a.bundleIdentifier()))
                || same(&stem(&path(a)))
                || same(&a.processIdentifier().to_string()))
    };
    if let Some(app) = running().iter().find(meant) {
        return Some(describe(app));
    }
    installed_as(name).or_else(|| known_as(name)).and_then(|path| not_running(&path))
}

/// Where the app is.
pub(crate) fn place(app: &App) -> Option<PathBuf> {
    let run = i32::try_from(app.run).ok().filter(|_| app.running);
    if let Some(run) = run.and_then(NSRunningApplication::runningApplicationWithProcessIdentifier) {
        return Some(path(&run));
    }
    installed_as(&app.name).or_else(|| known_as(&app.key)).filter(|p| not_running(p).as_ref() == Some(app))
}

/// An app by the system's name for it.
fn known_as(key: &str) -> Option<PathBuf> {
    let url =
        NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(key))?;
    Some(PathBuf::from(url.path()?.to_string()))
}

/// An installed app by its file's name.
fn installed_as(name: &str) -> Option<PathBuf> {
    let apps = kinds::folders().into_iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten();
    let is = |p: &PathBuf| {
        p.extension().is_some_and(|e| e == "app") && stem(p).to_lowercase() == name.to_lowercase()
    };
    apps.map(|e| e.path()).find(is)
}

fn not_running(path: &Path) -> Option<App> {
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(path.to_str()?))?;
    let key = text(bundle.bundleIdentifier());
    let kind = kinds::of(&key);
    Some(App { run: 0, name: stem(path), key, kind, running: false, installed: kinds::installed(path) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::hands::Kind;

    #[test]
    fn an_installed_app_is_found_by_its_files_name() {
        let path = installed_as("textedit").unwrap();
        let app = not_running(&path).unwrap();
        assert_eq!((app.name.as_str(), app.key.as_str()), ("TextEdit", "com.apple.TextEdit"));
        assert!(app.installed && !app.running && app.kind == Kind::Ordinary);
        assert_eq!(installed_as("no app has this name"), None);
        assert_eq!(installed_as("../TextEdit"), None);
    }

    #[test]
    fn a_process_is_known_by_when_it_began() {
        let own = i32::try_from(std::process::id()).unwrap();
        let (began, _) = started(own).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert!((now - 3600..=now).contains(&began), "{began} and it is {now}");
        assert_eq!(started(own), started(own));
        assert_eq!(started(i32::MAX), None);
        assert_ne!(is(own, "com.apple.finder"), Some(true));
    }

    #[test]
    fn a_process_that_ended_is_not_there() {
        assert!(there(std::process::id().try_into().unwrap()));
        let mut child = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let pid = child.id().try_into().unwrap();
        assert!(there(pid));
        child.kill().unwrap();
        // Nobody has asked yet what became of it, so its number is still taken.
        let end = clock::now() + std::time::Duration::from_secs(5);
        while there(pid) && clock::now() < end {
            std::thread::park_timeout(std::time::Duration::from_millis(1));
        }
        assert!(!there(pid));
        child.wait().unwrap();
    }
}
