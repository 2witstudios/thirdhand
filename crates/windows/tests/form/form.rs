//! The window, its controls and what they tell it.

use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, VIRTUAL_KEY, VK_F5, VK_F6};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::own;

const NAME: usize = 1;
const NEWS: usize = 2;
const PLAN: usize = 3;
const VOLUME: usize = 4;
const GO: usize = 5;
const OFF: usize = 6;
const BEFORE: usize = 7;
const READY: usize = 8;
const SAVE: usize = 9;
const EXPORT: usize = 10;
const SECRET: usize = 11;
const NAP: usize = 12;
const TABS: usize = 13;
const ROWS: usize = 14;
const LINES: usize = 15;
const RISE: usize = 16;
const SHUT: usize = 17;
const HOLLOW: usize = 18;

static BOOK: OnceLock<String> = OnceLock::new();
static SLOW: AtomicBool = AtomicBool::new(false);

pub(crate) fn told(line: &str) {
    if let Some(book) = BOOK.get() {
        write_to(book, line);
    }
}

fn write_to(book: &str, line: &str) {
    let file = std::fs::OpenOptions::new().append(true).create(true).open(book);
    if let Ok(mut file) = file {
        let _ = file.write_all((line.replace('\n', "⏎") + "\n").as_bytes());
    }
}

fn ask(h: HWND, message: u32, w: usize, l: isize) -> isize {
    // SAFETY: the messages used here carry numbers, or text that outlives the call.
    unsafe { SendMessageW(h, message, Some(WPARAM(w)), Some(LPARAM(l))) }.0
}

fn text(h: HWND) -> String {
    let mut b = [0u16; 512];
    // SAFETY: the buffer is passed with its length.
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn write(window: HWND, id: usize, words: &str) {
    // SAFETY: a control of ours.
    let _ = unsafe { SetDlgItemTextW(window, id as i32, &HSTRING::from(words)) };
}

fn command(window: HWND, id: usize, code: u32, control: HWND) {
    match (id, code) {
        (NAME, EN_CHANGE) => told(&format!("Name={}", text(control))),
        (NEWS, BN_CLICKED) => {
            told(if ask(control, BM_GETCHECK, 0, 0) == 1 { "News=on" } else { "News=off" });
        }
        (PLAN, CBN_SELCHANGE) => {
            told(if ask(control, CB_GETCURSEL, 0, 0) == 1 { "Plan=Team" } else { "Plan=Free" });
        }
        (GO, BN_CLICKED) => {
            told("Go");
            write(window, READY, "Went");
        }
        (OFF, BN_CLICKED) => told("Off"),
        (BEFORE, BN_CLICKED) => {
            told("Before");
            write(window, BEFORE, "After");
        }
        // It hangs, which is what the test is about.
        #[allow(clippy::disallowed_methods)]
        (NAP, BN_CLICKED) => {
            told("Nap");
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        (RISE, BN_CLICKED) => {
            told("Rise");
            // SAFETY: a window of ours, which hears of it as WM_TIMER.
            unsafe { SetTimer(Some(window), RISE, 200, None) };
        }
        (SHUT, _) => {
            told("Shut");
            // SAFETY: a window of ours.
            let _ = unsafe { DestroyWindow(window) };
        }
        (LINES, LBN_SELCHANGE) => told(&format!("Line={}", ask(control, LB_GETCURSEL, 0, 0))),
        (SAVE, _) => told("Save"),
        (HOLLOW, _) => told("Hollow"),
        (EXPORT, _) => told("Export"),
        _ => {}
    }
}

/// What the tabs and the table tell their window.
fn notified(l: LPARAM) {
    // SAFETY: such a message comes with this structure, and with the longer one if it is a table's.
    let (from, change) = unsafe {
        let head = &*(l.0 as *const NMHDR);
        (head, (head.code == LVN_ITEMCHANGED).then(|| &*(l.0 as *const NMLISTVIEW)))
    };
    if from.idFrom == TABS && from.code == TCN_SELCHANGE {
        told(&format!("Tab={}", ask(from.hwndFrom, TCM_GETCURSEL, 0, 0)));
    }
    if let Some(change) = change.filter(|c| c.uNewState & LVIS_SELECTED.0 != 0) {
        told(&format!("Row={}", change.iItem));
    }
}

/// Tabs, a table and a list, each of which has a way of its own to tell its window.
pub(crate) fn lists(window: HWND) {
    let tab = WS_TABSTOP.0 as i32;
    let tabs = add(window, w!("SysTabControl32"), "", tab, TABS, 10);
    let table = LVS_REPORT | LVS_SINGLESEL;
    let table = add(window, w!("SysListView32"), "", tab | table as i32, ROWS, 60);
    let lines = add(window, w!("ListBox"), "", tab | LBS_NOTIFY | WS_VSCROLL.0 as i32, LINES, 180);
    let mut head = [0u16];
    let head = LVCOLUMNW {
        mask: LVCF_TEXT | LVCF_WIDTH,
        cx: 150,
        pszText: PWSTR(head.as_mut_ptr()),
        ..Default::default()
    };
    ask(table, LVM_INSERTCOLUMNW, 0, &raw const head as isize);
    for (n, word) in ["One", "Two", "Three"].into_iter().enumerate() {
        let mut wide: Vec<u16> = word.encode_utf16().chain([0]).collect();
        let words = PWSTR(wide.as_mut_ptr());
        let one = TCITEMW { mask: TCIF_TEXT, pszText: words, ..Default::default() };
        ask(tabs, TCM_INSERTITEMW, n, &raw const one as isize);
    }
    for n in 0..60 {
        ask(lines, LB_ADDSTRING, 0, HSTRING::from(format!("Line {n}")).as_ptr() as isize);
        let mut wide: Vec<u16> = format!("Row {n}").encode_utf16().chain([0]).collect();
        let row =
            LVITEMW { mask: LVIF_TEXT, iItem: n, pszText: PWSTR(wide.as_mut_ptr()), ..Default::default() };
        ask(table, LVM_INSERTITEMW, 0, &raw const row as isize);
    }
}

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => command(h, w.0 & 0xFFFF, (w.0 >> 16) as u32, HWND(l.0 as _)),
        // TBM_GETPOS
        WM_HSCROLL => told(&format!("Volume={}", ask(HWND(l.0 as _), WM_USER, 0, 0))),
        WM_INITMENUPOPUP => {
            // SAFETY: a menu of ours, which came with the message.
            unsafe {
                let on = if GetForegroundWindow() == h { MF_ENABLED } else { MF_GRAYED };
                let _ = EnableMenuItem(HMENU(w.0 as _), SAVE as u32, MF_BYCOMMAND | on);
            }
        }
        WM_TIMER if w.0 == RISE => {
            // SAFETY: the timer of that button, which is for once.
            let _ = unsafe { KillTimer(Some(h), w.0) };
            slow(h, false);
            come_forward(h);
        }
        // For one click it is slow: it comes forward only a while after they pressed the button.
        WM_APP => slow(h, true),
        WM_LBUTTONDOWN if SLOW.swap(false, SeqCst) => {
            // SAFETY: a timer of this window's.
            unsafe { SetTimer(Some(h), RISE, 100, None) };
        }
        WM_NOTIFY => notified(l),
        // A second after these keys it starts a program, or opens a dialog. Both come up as any would.
        // SAFETY: a timer of this window's.
        WM_KEYDOWN if [VK_F5, VK_F6].contains(&VIRTUAL_KEY(w.0 as u16)) => unsafe {
            SetTimer(Some(h), w.0, 1000, None);
        },
        WM_TIMER => {
            // SAFETY: as above.
            let _ = unsafe { KillTimer(Some(h), w.0) };
            if w.0 == usize::from(VK_F5.0) {
                let me = std::env::current_exe().unwrap_or_default();
                let started = std::process::Command::new(me).args(["none", "started"]).spawn();
                told(&format!("started {}", started.is_ok()));
            } else {
                // SAFETY: the words outlive the call.
                unsafe { MessageBoxW(Some(h), w!("Is it theirs?"), w!("Dialog"), MB_OK) };
            }
        }
        WM_CHAR => told(&format!("key {}", w.0)),
        // SAFETY: ends this program's own loop.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(h, message, w, l) },
    }
    LRESULT(0)
}

fn menu() -> windows::core::Result<HMENU> {
    // SAFETY: menus made here; each belongs to the next once added, the last to the window.
    unsafe {
        let (bar, file, export) = (CreateMenu()?, CreatePopupMenu()?, CreatePopupMenu()?);
        AppendMenuW(export, MF_STRING, EXPORT, w!("As &text"))?;
        AppendMenuW(file, MF_STRING | MF_GRAYED, SAVE, w!("&Save\tCtrl+S"))?;
        AppendMenuW(file, MF_SEPARATOR, 0, None)?;
        AppendMenuW(file, MF_POPUP, export.0 as usize, w!("&Export"))?;
        AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File"))?;
        Ok(bar)
    }
}

fn add(window: HWND, class: PCWSTR, words: &str, style: i32, id: usize, y: i32) -> HWND {
    let (x, width, height) = if class == w!("Static") && id == 0 { (10, 80, 22) } else { (100, 200, 24) };
    let height = match id {
        PLAN => 200,
        TABS => 40,
        ROWS => 100,
        LINES => 60,
        _ => height,
    };
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style as u32);
    // SAFETY: the parent is ours, and the class is one of the system's.
    let made = unsafe {
        let (none, id) = (WINDOW_EX_STYLE(0), Some(HMENU(id as _)));
        CreateWindowExW(
            none,
            class,
            &HSTRING::from(words),
            style,
            x,
            y,
            width,
            height,
            Some(window),
            id,
            None,
            None,
        )
    };
    made.unwrap_or_default()
}

fn fill(window: HWND) {
    let (label, tab) = (w!("Static"), WS_TABSTOP.0 as i32);
    let border = WS_BORDER.0 as i32;
    add(window, label, "Name", 0, 0, 10);
    add(window, w!("Edit"), "", tab | border | ES_AUTOHSCROLL, NAME, 10);
    add(window, w!("Button"), "News", tab | BS_AUTOCHECKBOX, NEWS, 40);
    add(window, label, "Plan", 0, 0, 70);
    let plan = add(window, w!("ComboBox"), "", tab | CBS_DROPDOWNLIST, PLAN, 70);
    for option in [w!("Free"), w!("Team")] {
        ask(plan, CB_ADDSTRING, 0, option.0 as isize);
    }
    ask(plan, CB_SETCURSEL, 0, 0);
    add(window, label, "Volume", 0, 0, 100);
    let volume = add(window, w!("msctls_trackbar32"), "", tab, VOLUME, 100);
    // TBM_SETPOS; it goes from 0 to 100 by itself.
    ask(volume, WM_USER + 5, 1, 50);
    add(window, label, "Secret", 0, 0, 130);
    add(window, w!("Edit"), "hunter2", tab | border | ES_PASSWORD, SECRET, 130);
    add(window, w!("Button"), "Go", tab | BS_DEFPUSHBUTTON, GO, 160);
    let off = add(window, w!("Button"), "Off", tab, OFF, 190);
    // SAFETY: a control of ours.
    let _ = unsafe { EnableWindow(off, false) };
    add(window, w!("Button"), "Before", tab, BEFORE, 220);
    add(window, label, "Ready", 0, READY, 250);
    add(window, w!("Button"), "Nap", tab, NAP, 280);
    add(window, w!("Button"), "Rise", tab, RISE, 310);
}

/// Whether a click leaves this window where it is.
fn slow(window: HWND, on: bool) {
    SLOW.store(on, SeqCst);
    // SAFETY: a window of ours, and a number.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | if on { WS_EX_NOACTIVATE.0 as isize } else { 0 });
    }
}

/// As the app a person is using.
fn come_forward(window: HWND) {
    // SAFETY: takes handles and numbers, and the threads are parted again.
    unsafe {
        let (me, them) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
        let joined = me != them && AttachThreadInput(me, them, true).as_bool();
        let _ = SetForegroundWindow(window);
        if joined {
            let _ = AttachThreadInput(me, them, false);
        }
    }
}

/// A program the person has just started: a window and nothing else. It goes when it is closed.
pub(crate) fn started() {
    // SAFETY: the window and its class are this thread's, and live until the loop ends.
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("Started"), ..Default::default() };
        RegisterClassW(&class);
        let (name, style) = (class.lpszClassName, WS_OVERLAPPEDWINDOW | WS_VISIBLE);
        let ex = WINDOW_EX_STYLE(0);
        let made = CreateWindowExW(ex, name, name, style, 100, 100, 300, 200, None, None, None, None);
        let mut m = MSG::default();
        while made.is_ok() && GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    }
}

/// Puts a question to nobody in particular, and writes down what became of it.
pub(crate) fn question() {
    let from = std::time::Instant::now();
    let over = || from.elapsed() > std::time::Duration::from_secs(20);
    let words = "“Send”\nIt sends something.\nAsked by: tests";
    told(&format!("{:?}", windows_hands::question::confirm("Let an agent do this in Mail?", words, &over)));
}

pub(crate) fn note_in(book: String) {
    let _ = BOOK.set(book);
}

pub(crate) fn run(shows: &str) {
    let front = shows == "front";
    let bars = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_BAR_CLASSES | ICC_TAB_CLASSES | ICC_LISTVIEW_CLASSES,
    };
    // SAFETY: the window and its class are this thread's, and live until the loop ends.
    unsafe {
        let _ = InitCommonControlsEx(&bars);
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("ContractForm"),
            hInstance: module.into(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as _),
            ..Default::default()
        };
        RegisterClassW(&class);
        own::register();
        let title = if front { w!("Someone's app") } else { w!("Contract") };
        let menu = if front || shows == "hollow" { None } else { menu().ok() };
        let x = if front { 420 } else { 20 };
        let (style, plain) = (WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0));
        let made = CreateWindowExW(
            plain,
            class.lpszClassName,
            title,
            style,
            x,
            20,
            360,
            430,
            None,
            menu,
            None,
            None,
        );
        let Ok(window) = made else { return };
        if front {
            let _ = ShowWindow(window, SW_SHOW);
            come_forward(window);
        } else {
            match shows {
                "lists" => lists(window),
                "hollow" => {
                    add(window, own::CLASS, "Hollow", 0, HOLLOW, 10);
                    add(window, w!("Button"), "Go", WS_TABSTOP.0 as i32, GO, 60);
                }
                _ => fill(window),
            }
            // Only where it is asked for: whoever presses everything would press this too.
            if shows == "form" {
                add(window, own::CLASS, "Shut", WS_TABSTOP.0 as i32, SHUT, 340);
            }
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            // Whatever control has the focus, and apart from what the controls say.
            if let Some(book) = BOOK.get().filter(|_| !front && m.message == WM_KEYDOWN) {
                write_to(&format!("{book}.keys"), &format!("key {}", m.wParam.0));
            }
            // The other app has nothing to go to with Tab, and notes every key.
            if front || !IsDialogMessageW(window, &m).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}
