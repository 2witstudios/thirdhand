//! What apps announce, heard on one thread of its own. The person's hands are heard there too: see `touch`.
//!
//! Apps announce changes through accessibility events, which the system hands to a thread that asked
//! for them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use engine::hands::{Event, Moment, What};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, GetMessageW,
    MSG, OBJID_CARET, OBJID_CURSOR, OBJID_WINDOW, PostThreadMessageW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP,
};

use crate::{clock, desk, front, order, touch};

/// A request to listen to the process in `wParam`, or to stop doing so when `lParam` is 1.
const LISTEN: u32 = WM_APP + 1;
/// From the first event of UI Automation to the last of accessibility.
const FIRST: u32 = 0x4E00;
const LAST: u32 = 0xAFFF;

struct Line {
    process: Process,
    events: Vec<Event>,
    /// How many things were heard, ever.
    count: u64,
}

/// A process that can be asked whether it still runs. While this is held its number isn't given to another.
struct Process(HANDLE);
// SAFETY: a process handle may be used from any thread.
unsafe impl Send for Process {}

impl Process {
    fn open(pid: u32) -> Option<Process> {
        // SAFETY: takes no pointers.
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok().map(Process)
    }
    fn over(&self) -> bool {
        // SAFETY: the handle is ours and open.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, and this is its last use.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[derive(Default)]
struct Ears {
    lines: Mutex<HashMap<u32, Line>>,
    bell: Condvar,
    thread: AtomicU32,
    /// Since when we listen.
    began: AtomicU64,
    started: AtomicBool,
}

fn ears() -> &'static Ears {
    static EARS: OnceLock<Ears> = OnceLock::new();
    let ears = EARS.get_or_init(Ears::default);
    if !ears.started.swap(true, SeqCst) {
        touch::begin();
        ears.began.store(tick(), SeqCst);
        let (ready, is_ready) = channel();
        std::thread::spawn(move || run(&ready));
        let _ = is_ready.recv();
        front::missed();
    }
    ears
}

fn lines() -> MutexGuard<'static, HashMap<u32, Line>> {
    ears().lines.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The system's milliseconds.
pub(crate) fn tick() -> u64 {
    // SAFETY: takes nothing.
    unsafe { GetTickCount64() }
}

/// Begins to listen, before anything else touches an app.
pub(crate) fn start() {
    ears();
}

/// Whether this process is still there.
pub(crate) fn runs(pid: u32) -> bool {
    let known = lines().get(&pid).map(|l| !l.process.over());
    known.unwrap_or_else(|| Process::open(pid).is_some_and(|p| !p.over()))
}

/// Listens to an app from now on. False if it isn't running.
pub(crate) fn listen(pid: u32) -> bool {
    let mut lines = lines();
    if let Some(line) = lines.get(&pid) {
        if !line.process.over() {
            return true;
        }
        lines.remove(&pid);
        request(pid, false);
    }
    let Some(process) = Process::open(pid).filter(|p| !p.over()) else { return false };
    lines.insert(pid, Line { process, events: Vec::new(), count: 0 });
    request(pid, true);
    true
}

fn request(pid: u32, on: bool) {
    let thread = ears().thread.load(SeqCst);
    // SAFETY: carries numbers only.
    let _ = unsafe { PostThreadMessageW(thread, LISTEN, WPARAM(pid as usize), LPARAM(isize::from(!on))) };
}

/// What was heard of an app since the last time, waiting for something until then.
pub(crate) fn events(pid: u32, until: Moment) -> Vec<Event> {
    let mut all = lines();
    loop {
        if let Some(line) = all.get_mut(&pid) {
            if line.process.over() {
                line.events.push(Event { at: clock::now(), what: What::Quit });
            }
            if !line.events.is_empty() {
                return std::mem::take(&mut line.events);
            }
        }
        let left = clock::left(until);
        if left.is_zero() {
            return Vec::new();
        }
        all = ears().bell.wait_timeout(all, left).unwrap_or_else(PoisonError::into_inner).0;
    }
}

/// Goes on when `done` is true, or at the end of `most`: then false. Asked again whenever the app says
/// something, and every now and then because not everything is said.
pub(crate) fn until(pid: u32, most: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = clock::now() + most;
    let mut heard = count(pid);
    loop {
        if done() {
            return true;
        }
        if clock::left(end).is_zero() {
            return false;
        }
        heard = next(pid, heard, crate::quirks::UNANNOUNCED.min(clock::left(end)));
    }
}

/// How many things an app has announced.
pub(crate) fn count(pid: u32) -> u64 {
    lines().get(&pid).map_or(0, |l| l.count)
}

/// Waits until more than this many things were heard. What was heard stays for [`events`].
fn next(pid: u32, heard: u64, most: Duration) -> u64 {
    let quiet = |all: &mut HashMap<u32, Line>| all.get(&pid).is_none_or(|l| l.count == heard);
    let (all, _) =
        ears().bell.wait_timeout_while(lines(), most, quiet).unwrap_or_else(PoisonError::into_inner);
    all.get(&pid).map_or(heard, |l| l.count)
}

fn tell(pid: u32, what: What) {
    let mut lines = lines();
    let Some(line) = lines.get_mut(&pid) else { return };
    hear(line, what);
    drop(lines);
    ears().bell.notify_all();
}

fn hear(line: &mut Line, what: What) {
    line.count += 1;
    let at = clock::now();
    match line.events.last_mut() {
        Some(last) if what == What::Changed && last.what == what => last.at = at,
        _ => line.events.push(Event { at, what }),
    }
}

/// Since when we know what the person touches.
pub(crate) fn began() -> u64 {
    ears().began.load(SeqCst)
}

fn run(ready: &Sender<()>) {
    touch::listen();
    // SAFETY: takes nothing.
    ears().thread.store(unsafe { GetCurrentThreadId() }, SeqCst);
    let all = hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0);
    let switch = hook(EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH, 0);
    let mut hooks: HashMap<u32, HWINEVENTHOOK> = HashMap::new();
    let mut m = MSG::default();
    let _ = ready.send(());
    // SAFETY: the message lives here, and the loop ends with the program.
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        if m.message == LISTEN && m.hwnd.is_invalid() {
            let pid = m.wParam.0 as u32;
            let old =
                if m.lParam.0 == 0 { hooks.insert(pid, hook(FIRST, LAST, pid)) } else { hooks.remove(&pid) };
            if let Some(old) = old {
                // SAFETY: a hook this thread set.
                let _ = unsafe { UnhookWinEvent(old) };
            }
            continue;
        }
        // SAFETY: a message just received.
        unsafe { DispatchMessageW(&m) };
    }
    // SAFETY: as above.
    let _ = unsafe { UnhookWinEvent(all).ok().and_then(|()| UnhookWinEvent(switch).ok()) };
}

fn hook(first: u32, last: u32, pid: u32) -> HWINEVENTHOOK {
    // Nothing is left out of who is in front, whoever caused it.
    let ours = if pid == 0 { 0 } else { WINEVENT_SKIPOWNPROCESS };
    let how = WINEVENT_OUTOFCONTEXT | ours;
    // SAFETY: called on the thread that takes the messages, with a function that lives as long as the program.
    unsafe { SetWinEventHook(first, last, None, Some(heard), pid, 0, how) }
}

/// Something an app announced.
unsafe extern "system" fn heard(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    at: u32,
) {
    if event == EVENT_SYSTEM_DESKTOPSWITCH {
        return front::missed();
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        let window = window.0 as isize;
        let ago = Duration::from_millis((tick() as u32).wrapping_sub(at).into());
        return front::reported(window, Moment(clock::now().0.saturating_sub(ago)));
    }
    if object == OBJID_WINDOW.0 && [EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW].contains(&event) {
        order::lay_on_its_app(window.0 as isize);
    }
    // It comes from the app's thread, and names the desktop: that is what holds an app's windows.
    if event == EVENT_OBJECT_REORDER && window == desk::all() {
        return order::reordered();
    }
    // A blinking cursor or a window that moved shows nothing else.
    let blinks = object == OBJID_CARET.0 || object == OBJID_CURSOR.0;
    // Made or taken away isn't shown or hidden, which are said as well.
    if blinks || [EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY].contains(&event) {
        return;
    }
    let pid = desk::process_of(window.0 as isize);
    tell(pid, What::Changed);
}
