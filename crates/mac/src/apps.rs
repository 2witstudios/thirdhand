//! Which apps run, and which one is meant by a name.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};

use block2::RcBlock;
use engine::hands::App;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSBundle, NSOperationQueue, NSString};

use crate::{clock, kinds, lock, pool, quirks};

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

/// Has the main thread do this once, as soon as it is back in its loop, and waits for nobody. These are done in the order they are
/// asked for. In a pool, as whoever asks can be outside of any call, and what macOS makes for it would stay as long as the thread does.
pub(crate) fn on_main(does: impl FnOnce() + Send + 'static) {
    let does = Mutex::new(Some(does));
    let once = RcBlock::new(move || {
        let does = lock(&does).take();
        if let Some(does) = does {
            does();
        }
    });
    // SAFETY: all that the block holds may go to another thread.
    pool(|| unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&once) });
}

/// The running apps.
fn running() -> Vec<Retained<NSRunningApplication>> {
    let list = || NSWorkspace::sharedWorkspace().runningApplications().to_vec();
    by_main(list).unwrap_or_else(|| {
        clock::trace("the main thread is busy: the list of apps may be old");
        list()
    })
}

/// Has the kernel tell this of a process. Nothing if it doesn't, and then why not.
fn told_of<T>(pid: i32, what: i32, mut to: T) -> Result<T, Option<i32>> {
    unsafe extern "C" {
        fn proc_pidinfo(pid: i32, what: i32, arg: u64, to: *mut c_void, size: i32) -> i32;
    }
    let size = i32::try_from(size_of::<T>()).map_err(|_| None)?;
    // SAFETY: the place is ours and as large as is said. Only numbers are written there, and any bytes make such.
    let given = unsafe { proc_pidinfo(pid, what, 0, (&raw mut to).cast(), size) };
    if given == size { Ok(to) } else { Err(std::io::Error::last_os_error().raw_os_error()) }
}

/// `PROC_FLAG_INEXIT`: it is ending.
const ENDING: u32 = 4;

/// When a process began, in seconds and what is left in millionths. Nothing if it can't be known.
pub(crate) type Began = Option<(u64, u64)>;

/// When the process with this number began. Nothing also of one that is ending or that is another user's.
pub(crate) fn started(pid: i32) -> Began {
    /// `proc_bsdinfo` in `sys/proc_info.h`, of which only the end matters here.
    #[repr(C)]
    struct Info([u32; 30], u64, u64);
    /// `PROC_PIDTBSDINFO`.
    const ABOUT: i32 = 3;
    let info = told_of(pid, ABOUT, Info([0; 30], 0, 0)).ok()?;
    (info.0[0] & ENDING == 0).then_some((info.1, info.2))
}

/// Whether the process with this number has ended. One that is ending counts: it answers nothing any more, and was still there for up
/// to 69 ms after it was killed (macOS 26, run 52218294024). That the kernel won't say is no end: the short answer is given of every
/// user's processes, the longer one only of our own.
pub(crate) fn ended(pid: i32) -> bool {
    /// `PROC_PIDT_SHORTBSDINFO`, and in `proc_bsdshortinfo` the flags are the ninth number.
    const SHORT: i32 = 13;
    const GONE: i32 = 3;
    match told_of(pid, SHORT, [0_u32; 16]) {
        Ok(info) => info[8] & ENDING != 0,
        Err(why) => why == Some(GONE),
    }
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
    let there = !ended(pid);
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
#[path = "../tests/unit/apps.rs"]
mod tests;
