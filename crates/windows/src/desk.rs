//! The windows on the desktop, and which app each belongs to.

use std::collections::BTreeSet;
use std::path::PathBuf;

use engine::hands::{LONGEST_CALL, Moment};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, IsWindowEnabled, SetFocus, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
};
use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, ShellWindows};
use windows::Win32::UI::WindowsAndMessaging::{
    ES_PASSWORD, EnumChildWindows, EnumWindows, FindWindowW, GA_ROOT, GA_ROOTOWNER, GUITHREADINFO, GW_OWNER,
    GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW, GetClientRect, GetDesktopWindow, GetDlgCtrlID,
    GetForegroundWindow, GetGUIThreadInfo, GetParent, GetWindow, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NULL, WS_CAPTION, WS_EX_TOPMOST,
};
use windows::core::{BOOL, Interface, w};

use crate::{apps, clock, ears, quirks};

/// A visible window that stands by itself.
#[derive(Clone, Debug)]
pub(crate) struct Win {
    pub(crate) handle: isize,
    pub(crate) pid: u32,
    pub(crate) class: String,
}

/// The desktop's own, and those that only accompany another.
const NOT_APPS: [&str; 8] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "tooltips_class32",
    "IME",
    "MSCTFIME UI",
    // A pop-up's list, which is read with its pop-up.
    "ComboLBox",
];

pub(crate) fn at(handle: isize) -> HWND {
    HWND(handle as _)
}

pub(crate) fn class(handle: isize) -> String {
    let mut b = [0u16; 256];
    // SAFETY: the buffer is passed with its length; a window that is gone gives nothing.
    let n = unsafe { GetClassNameW(at(handle), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

pub(crate) fn title(handle: isize) -> String {
    let mut b = [0u16; 1024];
    // SAFETY: as above. The system keeps titles itself, so this doesn't wait for the app.
    let n = unsafe { GetWindowTextW(at(handle), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

pub(crate) fn process_of(handle: isize) -> u32 {
    let mut pid = 0;
    // SAFETY: writes to a number of ours.
    unsafe { GetWindowThreadProcessId(at(handle), Some(&mut pid)) };
    pid
}

/// When a process was started, in the system's milliseconds. 0 if it can't be told, as if it had always been there.
pub(crate) fn started(pid: u32) -> u64 {
    when(pid, false)
}

/// When it ended, likewise. For one that has. `ears` holds a handle to each app that something is done in, and only
/// that keeps the time here: without it an app that ended just now would seem to have ended long ago.
pub(crate) fn ended(pid: u32) -> u64 {
    when(pid, true)
}

fn when(pid: u32, end: bool) -> u64 {
    let units = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    let mut at = [FILETIME::default(); 4];
    let [made, over, inside, own] = &mut at;
    // SAFETY: writes to times of ours, and the handle is closed again.
    let ago = unsafe {
        let now = GetSystemTimeAsFileTime();
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().and_then(|process| {
            let told = GetProcessTimes(process, made, over, inside, own);
            let _ = CloseHandle(process);
            // The clock may have been set back since.
            told.ok().and_then(|()| units(now).checked_sub(units(if end { *over } else { *made })))
        })
    };
    ago.map_or(0, |ago| ears::tick().saturating_sub(ago / 10_000))
}

pub(crate) fn thread_of(handle: isize) -> u32 {
    // SAFETY: takes no pointers.
    unsafe { GetWindowThreadProcessId(at(handle), None) }
}

pub(crate) fn style(handle: isize) -> u32 {
    // SAFETY: takes no pointers; a window that is gone gives 0.
    unsafe { GetWindowLongW(at(handle), GWL_STYLE) as u32 }
}

pub(crate) fn parent(handle: isize) -> Option<isize> {
    // SAFETY: takes no pointers.
    unsafe { GetParent(at(handle)) }.ok().map(|h| h.0 as isize)
}

/// The window in front, unless the front is just changing hands. With Alt+Tab, Explorer puts an unseen window
/// of its own there for some 20 ms before the one that was chosen.
pub(crate) fn front() -> Option<isize> {
    // SAFETY: takes nothing.
    let h = unsafe { GetForegroundWindow() };
    (!h.is_invalid()).then_some(h.0 as isize).filter(|h| class(*h) != CHOOSING)
}

const CHOOSING: &str = "ForegroundStaging";

/// The lists of Alt+Tab and Win+Tab themselves, on Windows 11.
const LIST: &str = "XamlExplorerHostIslandWindow";

/// Whether Windows is just letting the person choose a window, with Alt+Tab or Win+Tab.
pub(crate) fn listed() -> bool {
    // SAFETY: takes nothing.
    [CHOOSING, LIST].contains(&class(unsafe { GetForegroundWindow() }.0 as isize).as_str())
}

/// Whether the person is choosing a window, or may be about to: before its list is there, the app in front is
/// there once more for some ms. Alt with Ctrl is how many keyboards write a letter.
pub(crate) fn choosing() -> bool {
    // SAFETY: takes a key's number.
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0.into()) } < 0;
    listed() || held(VK_LWIN) || held(VK_RWIN) || held(VK_MENU) && !held(VK_CONTROL)
}

/// Whether the person has something of Windows' own open: any key there can start an app or bring one forward.
pub(crate) fn in_a_launcher() -> bool {
    // SAFETY: takes nothing.
    is_launcher(unsafe { GetForegroundWindow() }.0 as isize)
}

/// Whether this is one of Windows' own surfaces: the start menu, the search, the taskbar, the lists of windows, the
/// notifications, the quick settings and whatever comes next. All of them lie on top of everything, have no title
/// bar, and belong to a program in Windows' own folder. Folders and the box of Win+R have one, and are windows
/// like any other.
pub(crate) fn is_launcher(window: isize) -> bool {
    let titled = titled(window);
    let own = |program: PathBuf| {
        std::env::var_os("SystemRoot").is_some_and(|root| {
            let [program, root] =
                [program.into_os_string(), root].map(|p| p.to_string_lossy().to_lowercase());
            program.strip_prefix(&root).is_some_and(|rest| rest.starts_with('\\'))
        })
    };
    always_on_top(window) && !titled && apps::image(process_of(window)).is_some_and(own)
}

/// What is laid behind such a window becomes one itself.
pub(crate) fn always_on_top(window: isize) -> bool {
    // SAFETY: takes a handle and a number.
    unsafe { GetWindowLongW(at(window), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

/// Who holds the right to come forward if it is given to the app of this window. A console's window is drawn by
/// another process than the one that Windows names, which has no windows: to give it that changes nothing,
/// though Windows says that it did. So there it is the desktop.
pub(crate) fn holder(window: isize) -> u32 {
    if class(window) == "ConsoleWindowClass" { process_of(shell()) } else { app_of(window) }
}

/// The desktop itself.
pub(crate) fn shell() -> isize {
    // SAFETY: the name outlives the call.
    unsafe { FindWindowW(w!("Progman"), None) }.map_or(0, |h| h.0 as isize)
}

/// Whether this is the desktop, in either of its two forms: all windows lie over it.
pub(crate) fn is_desktop(handle: isize) -> bool {
    handle == shell() || class(handle) == "WorkerW"
}

/// What holds the windows of all apps.
pub(crate) fn all() -> HWND {
    // SAFETY: takes nothing.
    unsafe { GetDesktopWindow() }
}

/// Puts a message in a window's queue. The app takes it as if it came from the system.
pub(crate) fn post(to: isize, message: u32, w: usize, l: isize) -> bool {
    // SAFETY: only messages that carry numbers are sent this way.
    unsafe { PostMessageW(Some(at(to)), message, WPARAM(w), LPARAM(l)) }.is_ok()
}

/// Asks a window something and gives its answer, if there is one in time.
///
/// While it answers, an app can't call out to others, so only ask what it can answer by itself:
/// whatever may open a dialog is posted.
pub(crate) fn ask(to: isize, message: u32, w: usize, l: isize, until: Moment) -> Option<usize> {
    let mut answer = 0usize;
    let most = clock::left(until).min(LONGEST_CALL).as_millis().max(1) as u32;
    // SAFETY: pointers in `l` are to text the system copies for messages of this kind, and outlive the call.
    let done: LRESULT = unsafe {
        SendMessageTimeoutW(at(to), message, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, most, Some(&mut answer))
    };
    (done.0 != 0).then_some(answer)
}

/// Whether the app behind a window still answers.
pub(crate) fn answers(handle: isize, until: Moment) -> bool {
    ask(handle, WM_NULL, 0, 0, until).is_some()
}

/// Whether a window is on the screen, minimised ones included.
pub(crate) fn shown(handle: isize) -> bool {
    // SAFETY: takes a handle; for a window that is gone it says no.
    unsafe { IsWindowVisible(at(handle)) }.as_bool()
}

extern "system" fn collect(h: HWND, into: LPARAM) -> BOOL {
    // SAFETY: `into` is the list the enumeration was begun with, and nobody else uses it meanwhile.
    unsafe { (*(into.0 as *mut Vec<isize>)).push(h.0 as isize) };
    true.into()
}

fn inside(handle: isize) -> Vec<isize> {
    let mut all: Vec<isize> = Vec::new();
    // SAFETY: the list outlives the enumeration, which is over when this returns.
    let _ = unsafe { EnumChildWindows(Some(at(handle)), Some(collect), LPARAM(&raw mut all as isize)) };
    all
}

/// The process of the app a window belongs to. One host draws the frame of every Store app; the app is
/// inside it.
pub(crate) fn owner(handle: isize) -> u32 {
    let pid = process_of(handle);
    if class(handle) != "ApplicationFrameWindow" {
        return pid;
    }
    let app = |w: &isize| process_of(*w) != pid && class(*w) == "Windows.UI.Core.CoreWindow";
    inside(handle).into_iter().find(app).map_or(pid, process_of)
}

/// The window that a control's own is in.
pub(crate) fn root(handle: isize) -> isize {
    // SAFETY: takes a handle; for none it gives none.
    unsafe { GetAncestor(at(handle), GA_ROOT) }.0 as isize
}

/// This window, or the one that can't be used as long as this is there: a dialog's owner. One that leaves its owner
/// usable stands for itself, as the person can have a text in it while an agent works in the other.
pub(crate) fn in_the_way_of(window: isize) -> isize {
    let owner = |w: isize| {
        // SAFETY: takes a handle; one that is gone has no owner.
        let owner = unsafe { GetWindow(at(w), GW_OWNER) }.ok()?;
        // SAFETY: as above.
        (!unsafe { IsWindowEnabled(owner) }.as_bool()).then_some(owner.0 as isize)
    };
    std::iter::successors(Some(window), |w| owner(*w)).take(20).last().unwrap_or(window)
}

/// The process of the app that a window is there for. Another process may show it: Chrome's file dialogs
/// come from a helper, and are owned by Chrome's window.
pub(crate) fn app_of(handle: isize) -> u32 {
    // SAFETY: an ordinary call.
    owner(unsafe { GetAncestor(at(handle), GA_ROOTOWNER) }.0 as isize)
}

/// Whether it has a title bar. A list that drops down has none.
pub(crate) fn titled(window: isize) -> bool {
    style(window) & WS_CAPTION.0 == WS_CAPTION.0
}

/// Every window there is, the topmost first: hidden ones too, and those of another desktop.
fn every() -> Vec<isize> {
    let mut all: Vec<isize> = Vec::new();
    // SAFETY: as in `inside`.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut all as isize)) };
    all
}

/// The same by their numbers.
pub(crate) fn open() -> BTreeSet<u64> {
    every().into_iter().map(|w| w as u64).collect()
}

/// Every app's visible windows, the topmost first.
pub(crate) fn windows() -> Vec<Win> {
    let shown = |h: &isize| {
        let mut cloaked = 0u32;
        // SAFETY: four bytes, as this attribute has. Windows on another desktop are cloaked.
        unsafe {
            let _ = DwmGetWindowAttribute(at(*h), DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            cloaked == 0 && IsWindowVisible(at(*h)).as_bool()
        }
    };
    let all = every().into_iter().filter(shown);
    let all = all.map(|handle| Win { handle, pid: owner(handle), class: class(handle) });
    all.filter(|w| !NOT_APPS.contains(&w.class.as_str())).collect()
}

/// An app's own windows.
pub(crate) fn windows_of(pid: u32, shows_folders: bool) -> Vec<Win> {
    let mut mine = windows();
    mine.retain(|w| w.pid == pid);
    if shows_folders && !mine.is_empty() {
        let folders = folders().unwrap_or_default();
        mine.retain(|w| folders.contains(&w.handle));
    }
    mine
}

/// The file manager's windows that show a real folder. Its others are settings, the Run dialog and such.
fn folders() -> windows::core::Result<Vec<isize>> {
    let (mut real, mut other) = (Vec::new(), Vec::new());
    // SAFETY: ordinary calls on interfaces that live until the end of the block.
    unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        for i in 0..shell.Count()? {
            let Ok(tab) = shell.Item(&i.into()).and_then(|d| d.cast::<IWebBrowser2>()) else { continue };
            let place = tab.LocationURL().unwrap_or_default().to_string();
            // A window counts only if every tab in it is a folder.
            if place.starts_with("file:///") { &mut real } else { &mut other }.push(tab.HWND()?.0);
        }
    }
    real.retain(|h| !other.contains(h));
    Ok(real)
}

/// A control's number in its window.
pub(crate) fn id_in_parent(handle: isize) -> usize {
    // SAFETY: takes a handle.
    unsafe { GetDlgCtrlID(at(handle)) as usize }
}

/// The window with the focus of the thread this window belongs to.
pub(crate) fn focus_of(handle: isize) -> Option<isize> {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: the structure says its own size.
    unsafe { GetGUIThreadInfo(thread_of(handle), &mut info) }.ok()?;
    (!info.hwndFocus.is_invalid()).then_some(info.hwndFocus.0 as isize)
}

/// Two threads that share their focus and keys, for as long as this lives.
pub(crate) struct Joined(u32, u32);

impl Joined {
    pub(crate) fn new(one: u32, other: u32) -> Option<Joined> {
        // SAFETY: takes numbers.
        (one != other && unsafe { AttachThreadInput(one, other, true) }.as_bool())
            .then_some(Joined(one, other))
    }
}

impl Drop for Joined {
    fn drop(&mut self) {
        // SAFETY: undoes what `new` did.
        let _ = unsafe { AttachThreadInput(self.0, self.1, false) };
    }
}

/// Puts an app's own focus on one of its windows. The app stays behind.
pub(crate) fn focus_on(handle: isize) -> bool {
    if focus_of(handle) == Some(handle) {
        return true;
    }
    // SAFETY: takes nothing.
    let me = unsafe { GetCurrentThreadId() };
    let Some(joined) = Joined::new(me, thread_of(handle)) else { return false };
    // SAFETY: takes a handle.
    let _ = unsafe { SetFocus(Some(at(handle))) };
    drop(joined);
    crate::ears::until(process_of(handle), quirks::FRONT, || focus_of(handle) == Some(handle))
}

/// Clicks in a window at this place of the screen, if it is in view there. The pointer doesn't move.
pub(crate) fn click(handle: isize, x: i32, y: i32) -> bool {
    let (mut p, mut inside) = (POINT { x, y }, RECT::default());
    // SAFETY: both structures are ours.
    let known = unsafe {
        ScreenToClient(at(handle), &mut p).as_bool() && GetClientRect(at(handle), &mut inside).is_ok()
    };
    if !known || p.x < 0 || p.y < 0 || p.x >= inside.right || p.y >= inside.bottom {
        return false;
    }
    let place = (p.y << 16 | p.x & 0xFFFF) as isize;
    // Once it is down it is pressed, whatever becomes of the rest.
    let down = post(handle, WM_LBUTTONDOWN, 1, place);
    if down {
        post(handle, WM_LBUTTONUP, 0, place);
    }
    down
}

/// Whether it is a classic password field.
pub(crate) fn hides_text(handle: isize) -> bool {
    class(handle).to_lowercase().contains("edit") && style(handle) & ES_PASSWORD as u32 != 0
}
