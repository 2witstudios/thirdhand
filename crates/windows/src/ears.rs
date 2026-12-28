//! What apps announce and what the person's hands do, heard on one thread of its own.
//!
//! Apps announce changes through accessibility events, which the system hands to a thread that asked
//! for them. The person's keys and clicks come as raw input. Which one is asked only for changing windows.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use engine::hands::{Event, Moment, What};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN,
    VK_SHIFT,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK,
    RIM_TYPEKEYBOARD, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_CREATE,
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER,
    EVENT_OBJECT_SHOW, EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, GetMessageW, HWND_MESSAGE, MSG,
    OBJID_CARET, OBJID_CURSOR, OBJID_WINDOW, PostThreadMessageW, RI_KEY_BREAK, RegisterClassW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_INPUT,
    WNDCLASSW,
};
use windows::core::w;

use crate::process::Process;
use crate::{claim, clicks, clock, desk, front, held, order};

/// Marks keys sent from here, so they don't count as the person's.
pub(crate) const OURS: usize = 0x3368_6E64;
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
    /// When the person last pressed a key or a button in it, in the system's milliseconds.
    used: u64,
}

#[derive(Default)]
struct Ears {
    lines: Mutex<HashMap<u32, Line>>,
    bell: Condvar,
    thread: AtomicU32,
    /// When the person last pressed a key or a button, in the system's milliseconds.
    touched: AtomicU64,
    /// How often they did. The milliseconds go in steps of 16.
    touches: AtomicU64,
    /// When they last clicked, or pressed a key that can bring an app forward.
    switched: AtomicU64,
    /// The app they last clicked in, unless they have pressed a key since.
    clicked: AtomicU32,
    /// Whether the last key they pressed was Escape, which leaves a list of windows without a choice.
    escaped: AtomicBool,
    /// Since when we listen.
    began: AtomicU64,
    started: AtomicBool,
}

fn ears() -> &'static Ears {
    static EARS: OnceLock<Ears> = OnceLock::new();
    let ears = EARS.get_or_init(Ears::default);
    if !ears.started.swap(true, SeqCst) {
        ears.touched.store(last_input(), SeqCst);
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

/// Before we listened, the system's own note has to do. It counts the pointer's moves too.
fn last_input() -> u64 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: the structure says its own size.
    let known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
    let now = tick();
    if known { now - u64::from((now as u32).wrapping_sub(last.dwTime)) } else { now }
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
    lines.insert(pid, Line { process, events: Vec::new(), count: 0, used: 0 });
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

/// Goes on when `done` is true, or at the end of `most`: then false. Asked at each word of the app's, and in between.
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

pub(crate) fn tell(pid: u32, what: What) {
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

/// How long ago the person last used the keyboard or a mouse button. Nothing while they hold a key that
/// would change ours.
pub(crate) fn idle() -> Duration {
    if holding() { Duration::ZERO } else { since_touched() }
}

/// Whether the person holds such a key.
pub(crate) fn holding() -> bool {
    // SAFETY: takes a key's number.
    let held = |k: u16| unsafe { GetAsyncKeyState(i32::from(k)) } < 0;
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| held(k.0))
}

/// Whether the person used the keyboard or a mouse button after that.
pub(crate) fn touched_since(tick: u64) -> bool {
    ears().touched.load(SeqCst) > tick
}

/// Waits this long, or until the person touches something. False if they did. It doesn't sleep: Windows wakes a thread up to 16 ms late.
pub(crate) fn untouched(most: Duration) -> bool {
    let (end, before) = (clock::now() + most, ears().touches.load(SeqCst));
    let quiet = || ears().touches.load(SeqCst) == before;
    while quiet() && clock::now() < end {
        std::thread::yield_now();
    }
    quiet()
}

/// How long ago the person last touched something, whatever they hold now.
pub(crate) fn since_touched() -> Duration {
    Duration::from_millis(tick().saturating_sub(ears().touched.load(SeqCst)))
}

/// Whether the person pressed a key or a button in this app since then.
pub(crate) fn used_since(pid: u32, tick: u64) -> bool {
    lines().get(&pid).is_some_and(|l| l.used >= tick)
}

/// Since when we know what the person touches.
pub(crate) fn began() -> u64 {
    ears().began.load(SeqCst)
}

/// Whether an app got the last of what the person did.
pub(crate) fn clicked_last(pid: u32) -> bool {
    ears().clicked.load(SeqCst) == pid
}

/// How long ago the person last did something that can bring an app forward. Typing isn't that.
pub(crate) fn since_called() -> Duration {
    Duration::from_millis(tick().saturating_sub(ears().switched.load(SeqCst)))
}

/// Whether they left it at that: Escape was the last key.
pub(crate) fn escaped() -> bool {
    ears().escaped.load(SeqCst)
}

/// Whether the person may have chosen a window since then.
pub(crate) fn switched_since(tick: u64) -> bool {
    ears().switched.load(SeqCst) >= tick
}

fn run(ready: &Sender<()>) {
    // SAFETY: the class and its name live as long as the program, and the window belongs to this thread.
    let window = unsafe {
        let class =
            WNDCLASSW { lpfnWndProc: Some(hands), lpszClassName: w!("thirdhand ears"), ..Default::default() };
        RegisterClassW(&class);
        let (ex, style, parent) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0), Some(HWND_MESSAGE));
        CreateWindowExW(ex, class.lpszClassName, None, style, 0, 0, 0, 0, parent, None, None, None)
    };
    if let Ok(window) = window {
        // 6 is a keyboard, 2 a mouse.
        let device = |usage| RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: usage,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: window,
        };
        // SAFETY: the devices are passed with their size, and the window is ours.
        let _ = unsafe { RegisterRawInputDevices(&[6, 2].map(device), size_of::<RAWINPUTDEVICE>() as u32) };
    }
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
    if object == OBJID_WINDOW.0 && [EVENT_OBJECT_HIDE, EVENT_OBJECT_CLOAKED].contains(&event) {
        claim::hidden(window.0 as isize);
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

/// The person's hands. Only that a key or button was pressed, and whether it is one that changes windows.
unsafe extern "system" fn hands(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_INPUT {
        let (mut raw, mut size) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
        let (header, into) = (size_of::<RAWINPUTHEADER>() as u32, (&raw mut raw).cast());
        // SAFETY: the buffer is as big as it is said to be, and the handle came with this message.
        let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(into), &mut size, header) };
        if got != u32::MAX && raw.header.dwType == RIM_TYPEKEYBOARD.0 {
            // SAFETY: the type says which of the union it is.
            let key = unsafe { raw.data.keyboard };
            if key.ExtraInformation as usize != OURS {
                let switches = [VK_MENU.0, VK_LWIN.0, VK_RWIN.0].contains(&key.VKey) || desk::in_a_launcher();
                touched(switches, desk::front());
                if u32::from(key.Flags) & RI_KEY_BREAK == 0
                    && let Some(window) = front::lent()
                {
                    tell(desk::app_of(window), What::KeyWent);
                    // Their next letter is for their own app, whatever the step still wants. This thread has to hear it, so another asks.
                    drop(std::thread::spawn(front::give_back));
                }
                ears().clicked.store(0, SeqCst);
                let was = ears().escaped.load(SeqCst) && u32::from(key.Flags) & RI_KEY_BREAK != 0;
                ears().escaped.store(was || key.VKey == VK_ESCAPE.0, SeqCst);
            }
        } else if got != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE.0 {
            // SAFETY: the type says which of the union it is.
            let buttons = unsafe { raw.data.mouse.Anonymous.Anonymous.usButtonFlags };
            // 1, 4 and 16: the left, right and middle button went down.
            if buttons & 21 != 0 {
                let window = clicks::under_the_pointer();
                touched(true, Some(window));
                ears().clicked.store(desk::app_of(window), SeqCst);
                ears().escaped.store(false, SeqCst);
            }
        }
    }
    // SAFETY: passed on as it came.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// While the front changes nobody has it, and what they press can be for any app.
fn touched(switches: bool, window: Option<isize>) {
    ears().touched.store(tick(), SeqCst);
    ears().touches.fetch_add(1, SeqCst);
    let app = window.map(desk::app_of);
    claim::person(window);
    lines().iter_mut().filter(|(pid, _)| app.is_none_or(|a| a == **pid)).for_each(|(_, l)| l.used = tick());
    held::let_go();
    if switches {
        ears().switched.store(tick(), SeqCst)
    }
}
