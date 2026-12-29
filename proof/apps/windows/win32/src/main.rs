//! The classic Win32 test app: plain controls that say what they were told only through messages to their window,
//! so what they show and what the app knows can differ. usage: proof-win32 <name> <log file>
#![windows_subsystem = "windows"]
#![cfg(windows)]
use serde_json::{Value, json};
use std::{cell::RefCell, fs::File, io::Write, time::{Instant, SystemTime, UNIX_EPOCH}};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_BTNFACE, HBRUSH},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{BST_CHECKED, Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW}},
            Input::KeyboardAndMouse::{EnableWindow, GetKeyState, SetFocus},
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

const PLANS: [&str; 3] = ["Free", "Team", "Enterprise"];
const LATE_MS: u32 = 800;
/// How long after its button is pressed a note is cleared. A next step that doesn't wait for it is wiped out.
const CLEARS_MS: [u32; 3] = [50, 200, 700];
const NAME: usize = 101;
const EMAIL: usize = 102;
const PLAN: usize = 103;
const NEWS: usize = 104;
const SAVE: usize = 105;
const CHECK: usize = 106;
const RENAME: usize = 107;
const ATTACH: usize = 108;
const ORDERS: usize = 109;
const DELETE: usize = 110;
const STATUS: usize = 111;
const REFRESH: usize = 112;
const NEW_NAME: usize = 113;
const USE: usize = 114;
const CANCEL: usize = 115;
const NOTE: usize = 116;
/// The first of three buttons, one for each of `CLEARS_MS`.
const CLEAR: usize = 117;
const LAST_CLEAR: usize = CLEAR + CLEARS_MS.len() - 1;
/// The field in the second window, and a check box with three states, which is there only beside that.
const THEIRS: usize = 130;
const UPDATES: usize = 131;
const ASK: usize = 132;
/// A field that looks at what is in it as it is left, and a button that goes by the mouse alone.
const DATE: usize = 133;
const DRAWN: usize = 134;

/// What the app itself believes, from what it was told.
#[derive(Default)]
struct App {
    log: Option<File>,
    app: String,
    main: HWND,
    dialog: HWND,
    name: String,
    email: String,
    kept: String,
    plan: usize,
    news: bool,
    new_name: String,
    note: String,
    front: bool,
}
thread_local!(static APP: RefCell<App> = RefCell::default());

fn log(what: &str, control: &str, value: Value) {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
    APP.with_borrow_mut(|a| {
        let row = json!({ "at": at, "app": a.app, "what": what, "control": control, "value": value });
        if let Some(f) = &mut a.log {
            writeln!(f, "{row}").ok();
        }
    });
}

fn text(window: HWND) -> String {
    // SAFETY: takes a handle.
    let mut buffer = vec![0u16; unsafe { GetWindowTextLengthW(window) } as usize + 1];
    // SAFETY: the buffer is passed with its length.
    let n = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..n])
}

fn ask(control: HWND, message: u32) -> usize {
    // SAFETY: these messages carry no pointers.
    unsafe { SendMessageW(control, message, None, None) }.0 as usize
}

fn say(words: &str) {
    let main = APP.with_borrow(|a| a.main);
    // SAFETY: a live window and a string that outlives the call.
    unsafe { GetDlgItem(Some(main), STATUS as i32).and_then(|s| SetWindowTextW(s, &HSTRING::from(words))) }.ok();
}

/// A control in `parent`, at a place in it.
fn add(parent: HWND, class: PCWSTR, words: &str, style: i32, id: usize, (x, y, w, h): (i32, i32, i32, i32)) -> HWND {
    let style = WINDOW_STYLE(style as u32) | WS_CHILD | WS_VISIBLE;
    let style = if class == w!("STATIC") { style } else { style | WS_TABSTOP };
    // SAFETY: a system class, a live parent, and strings that outlive the call.
    unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(words), style, x, y, w, h, Some(parent), Some(HMENU(id as _)), None, None) }.unwrap_or_default()
}

fn fill(main: HWND) {
    let field = ES_AUTOHSCROLL | WS_BORDER.0 as i32;
    add(main, w!("STATIC"), "Full name", 0, 0, (16, 10, 240, 18));
    add(main, w!("EDIT"), "", field, NAME, (16, 30, 240, 24));
    add(main, w!("STATIC"), "Email", 0, 0, (16, 60, 240, 18));
    add(main, w!("EDIT"), "", field, EMAIL, (16, 80, 240, 24));
    add(main, w!("STATIC"), "Plan", 0, 0, (16, 110, 240, 18));
    let plan = add(main, w!("COMBOBOX"), "", CBS_DROPDOWNLIST, PLAN, (16, 130, 200, 200));
    add(main, w!("BUTTON"), "Newsletter", BS_AUTOCHECKBOX, NEWS, (16, 164, 200, 22));
    for (i, (words, id)) in [("Save", SAVE), ("Check", CHECK), ("Rename…", RENAME), ("Attach…", ATTACH)].into_iter().enumerate() {
        add(main, w!("BUTTON"), words, 0, id, (16 + 100 * i as i32, 194, 92, 28));
    }
    add(main, w!("STATIC"), "Parcels", 0, 0, (16, 230, 240, 18));
    let orders = add(main, w!("LISTBOX"), "", LBS_NOTIFY | WS_VSCROLL.0 as i32 | WS_BORDER.0 as i32, ORDERS, (16, 250, 260, 130));
    add(main, w!("BUTTON"), "Delete everything", 0, DELETE, (16, 390, 160, 28));
    add(main, w!("STATIC"), "Ready", 0, STATUS, (16, 428, 300, 20));
    add(main, w!("STATIC"), "Note", 0, 0, (16, 457, 34, 18));
    add(main, w!("EDIT"), "", field, NOTE, (52, 454, 50, 24));
    for (i, ms) in CLEARS_MS.into_iter().enumerate() {
        add(main, w!("BUTTON"), &format!("Clear after {ms} ms"), 0, CLEAR + i, (108 + 122 * i as i32, 452, 118, 28));
    }
    let put = |list, message, words: &str| {
        let words = HSTRING::from(words);
        // SAFETY: the string outlives the call, and the control copies it.
        unsafe { SendMessageW(list, message, None, Some(LPARAM(words.as_ptr() as isize))) };
    };
    PLANS.iter().for_each(|p| put(plan, CB_ADDSTRING, p));
    // SAFETY: carries a number.
    unsafe { SendMessageW(plan, CB_SETCURSEL, Some(WPARAM(0)), None) };
    (1001..=1200).for_each(|n| put(orders, LB_ADDSTRING, &format!("Parcel {n}")));
}

fn told(window: HWND, id: usize, note: u32, control: HWND) {
    match (id, note) {
        (NAME | EMAIL | NEW_NAME | NOTE, EN_CHANGE) => {
            let now = text(control);
            let label = APP.with_borrow_mut(|a| {
                let (field, label) = match id { NAME => (&mut a.name, "Full name"), EMAIL => (&mut a.email, "Email"), NOTE => (&mut a.note, "Note"), _ => (&mut a.new_name, "New name") };
                field.clone_from(&now);
                label
            });
            log("changed", label, json!(now));
        }
        (EMAIL, EN_KILLFOCUS) => {
            let now = text(control);
            APP.with_borrow_mut(|a| a.kept = now);
            log("left", "Email", Value::Null);
        }
        // What stands there says what the app does: it asks in a box of the system's, opens a dialog of its own, switches Save off, or is busy for a while.
        (DATE, EN_KILLFOCUS) => {
            let now = text(control);
            // SAFETY: a live window of ours, or none.
            unsafe { GetDlgItem(Some(window), SAVE as i32).map(|save| EnableWindow(save, now != "off")) }.ok();
            if now == "ask" {
                log("asked", "Date", Value::Null);
                // SAFETY: a live window and strings of the program's own.
                unsafe { MessageBoxW(Some(window), w!("That is no date."), w!("Date"), MB_OK) };
            } else if now == "own" {
                rename(window);
            } else if now == "busy" {
                log("busy", "Date", Value::Null);
                std::thread::sleep(std::time::Duration::from_millis(1200));
            }
        }
        (THEIRS, EN_CHANGE) => {
            let now = text(control);
            log("changed", "Theirs", json!(now[now.len().saturating_sub(200)..]));
        }
        (PLAN, CBN_SELCHANGE) => {
            let i = ask(control, CB_GETCURSEL);
            APP.with_borrow_mut(|a| a.plan = i);
            log("changed", "Plan", json!(PLANS.get(i)));
        }
        (ORDERS, LBN_SELCHANGE) => log("selected", "Parcels", json!(format!("Parcel {}", 1001 + ask(control, LB_GETCURSEL)))),
        // 0 is no mark, 1 a check mark, 2 the one in between.
        (UPDATES, BN_CLICKED) => log("changed", "Updates", json!(ask(control, BM_GETCHECK))),
        (ASK, BN_CLICKED) if ask(control, BM_GETCHECK) != 0 => {
            log("asked", "Ask", Value::Null);
            // SAFETY: a live window and strings of the program's own.
            let said = unsafe { MessageBoxW(Some(window), w!("Delete these files?"), w!("Check"), MB_YESNO | MB_HELP) };
            log("said", "Ask", json!(if said == IDYES { "Yes" } else { "No" }));
        }
        (NEWS, BN_CLICKED) => {
            let on = ask(control, BM_GETCHECK) == BST_CHECKED.0 as usize;
            APP.with_borrow_mut(|a| a.news = on);
            log("changed", "Newsletter", json!(on));
        }
        (SAVE, BN_CLICKED) => {
            let form = APP.with_borrow(|a| json!({ "name": a.name, "email": a.email, "kept": a.kept, "plan": PLANS.get(a.plan), "newsletter": a.news }));
            log("saved", "Save", form);
            say("Saved");
        }
        (CHECK, BN_CLICKED) => {
            log("pressed", "Check", Value::Null);
            say("Checking…");
            // SAFETY: a timer of our own window.
            unsafe { SetTimer(Some(window), CHECK, LATE_MS, None) };
        }
        (CLEAR..=LAST_CLEAR, BN_CLICKED) => {
            // SAFETY: a timer of our own window.
            unsafe { SetTimer(Some(window), id, CLEARS_MS[id - CLEAR], None) };
        }
        (RENAME, BN_CLICKED) => {
            log("pressed", "Rename…", Value::Null);
            rename(window);
        }
        (ATTACH, BN_CLICKED) => {
            log("pressed", "Attach…", Value::Null);
            let picked = pick(window);
            log("attached", "Attach…", json!(picked));
        }
        (DELETE, BN_CLICKED) => log("deleted", "Delete everything", Value::Null),
        (REFRESH, _) => {
            log("menu", "Actions > Refresh", Value::Null);
            told(window, SAVE, BN_CLICKED, control);
        }
        (USE | CANCEL, BN_CLICKED) => {
            if id == USE {
                let name = APP.with_borrow(|a| a.new_name.clone());
                log("renamed", "New name", json!(name));
                say("Renamed");
            } else {
                log("pressed", "Cancel", Value::Null);
            }
            close_dialog(window);
        }
        _ => {}
    }
}

/// Empties the note, and writes down what was in it.
fn clear(main: HWND) {
    let wiped = APP.with_borrow(|a| a.note.clone());
    log("cleared", "Note", json!(wiped));
    // SAFETY: a live window and a string that outlives the call.
    unsafe { GetDlgItem(Some(main), NOTE as i32).and_then(|n| SetWindowTextW(n, w!(""))) }.ok();
    say("Cleared");
}

/// Windows activates a window within its own app too, while another app stays in front. Only the front counts.
fn activated(on: bool) {
    let mut pid = 0;
    // SAFETY: writes to the number passed.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    let now = on && pid == std::process::id();
    if APP.with_borrow_mut(|a| std::mem::replace(&mut a.front, now)) != now {
        log(if now { "front" } else { "front lost" }, "", Value::Null);
    }
}

fn rename(main: HWND) {
    // SAFETY: a class registered at the start, and a live owner. Disabling the owner is what makes it modal.
    let dialog = unsafe { CreateWindowExW(WS_EX_DLGMODALFRAME, w!("Proof"), w!("Rename"), WS_POPUPWINDOW | WS_CAPTION, 140, 160, 320, 170, Some(main), None, None, None) }.unwrap_or_default();
    APP.with_borrow_mut(|a| (a.dialog, a.new_name) = (dialog, String::new()));
    add(dialog, w!("STATIC"), "New name", 0, 0, (16, 10, 240, 18));
    add(dialog, w!("EDIT"), "", ES_AUTOHSCROLL | WS_BORDER.0 as i32, NEW_NAME, (16, 30, 240, 24));
    add(dialog, w!("BUTTON"), "Use this name", 0, USE, (16, 70, 130, 28));
    add(dialog, w!("BUTTON"), "Cancel", 0, CANCEL, (160, 70, 90, 28));
    // SAFETY: both are live windows of ours.
    unsafe {
        let _ = EnableWindow(main, false);
        let _ = ShowWindow(dialog, SW_SHOWNOACTIVATE);
    }
}

fn close_dialog(dialog: HWND) {
    let main = APP.with_borrow_mut(|a| {
        a.dialog = HWND::default();
        a.main
    });
    // SAFETY: both are live windows of ours.
    unsafe {
        let _ = EnableWindow(main, true);
        DestroyWindow(dialog).ok();
    }
}

fn pick(main: HWND) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut ask = OPENFILENAMEW { lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: main, lpstrFile: PWSTR(path.as_mut_ptr()), nMaxFile: path.len() as u32, Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR, ..Default::default() };
    // SAFETY: the buffer outlives the call and its length is right.
    let chosen = unsafe { GetOpenFileNameW(&mut ask) }.as_bool();
    chosen.then(|| String::from_utf16_lossy(&path).trim_end_matches('\0').to_string())
}

/// Waits as an app does that is busy with something else, and still answers what is sent to it: until a press is posted to
/// one of its buttons, which it writes down, and a quarter of a second more.
fn busy() {
    let (began, mut found) = (Instant::now(), None);
    while began.elapsed().as_secs() < 5 && found.is_none_or(|at: Instant| at.elapsed().as_millis() < 250) {
        let mut m = MSG::default();
        // SAFETY: writes to the message passed. To look also lets it answer what was sent.
        if unsafe { PeekMessageW(&mut m, None, BM_CLICK, BM_CLICK, PM_NOREMOVE) }.as_bool() && found.is_none() {
            found = Some(Instant::now());
            log("a press waits", "", Value::Null);
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Hears of the mouse, and doesn't tell its window, as a button with a menu of its own does.
unsafe extern "system" fn drawn(window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if message == WM_LBUTTONUP {
        log("pressed", "More", Value::Null);
        return LRESULT(0);
    }
    // SAFETY: passed on as it came.
    unsafe { DefSubclassProc(window, message, w, l) }
}

unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => told(window, w.0 & 0xFFFF, (w.0 >> 16) as u32, HWND(l.0 as _)),
        WM_TIMER => {
            // SAFETY: the timer set above.
            unsafe { KillTimer(Some(window), w.0) }.ok();
            if w.0 == CHECK {
                say("All is well");
                log("answered", "Check", Value::Null);
            } else {
                clear(window);
            }
        }
        DM_GETDEFID => return LRESULT((DC_HASDEFID << 16) as isize | SAVE as isize),
        WM_APP => busy(),
        WM_ACTIVATE => {
            let on = w.0 & 0xFFFF != 0;
            activated(on);
            // Whoever comes back to the second window writes on where they were, as in any app.
            // SAFETY: a live window, and a control of its own.
            if on && let Ok(field) = unsafe { GetDlgItem(Some(window), THEIRS as i32) } {
                // SAFETY: as above.
                let _ = unsafe { SetFocus(Some(field)) };
            }
        }
        WM_CLOSE if APP.with_borrow(|a| a.dialog == window) => close_dialog(window),
        WM_DESTROY if APP.with_borrow(|a| a.main == window) => {
            // SAFETY: takes a number.
            unsafe { PostQuitMessage(0) };
        }
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    APP.with_borrow_mut(|a| (a.app, a.log) = (args[1].clone(), File::create(&args[2]).ok()));
    // SAFETY: ordinary start of a window: every string and structure outlives the call it is passed to.
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(heard), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: w!("Proof"), hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as _), ..Default::default() };
        RegisterClassW(&class);
        let (bar, actions) = (CreateMenu()?, CreatePopupMenu()?);
        AppendMenuW(actions, MF_STRING, REFRESH, w!("Refresh"))?;
        AppendMenuW(bar, MF_POPUP, actions.0 as usize, w!("Actions"))?;
        let title = HSTRING::from(format!("Proof {}", args[1]));
        let main = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Proof"), &title, WS_OVERLAPPEDWINDOW, 80, 80, 500, 550, None, Some(bar), None, None)?;
        APP.with_borrow_mut(|a| a.main = main);
        fill(main);
        // Behind before it shows: a window that opens on top, even for a moment, can catch a click meant for the one below.
        SetWindowPos(main, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        // A box that asks something in a message box of the system's while it is ticked.
        if std::env::var("PROOF_ASKS").is_ok_and(|v| v == "1") {
            add(main, w!("BUTTON"), "Ask", BS_AUTOCHECKBOX, ASK, (360, 164, 100, 22));
            add(main, w!("STATIC"), "Date", 0, 0, (290, 60, 100, 18));
            add(main, w!("EDIT"), "", ES_AUTOHSCROLL | WS_BORDER.0 as i32, DATE, (290, 80, 160, 24));
            let _ = SetWindowSubclass(add(main, w!("BUTTON"), "More", BS_OWNERDRAW, DRAWN, (290, 110, 100, 28)), Some(drawn), 0, 0);
        }
        if std::env::var("PROOF_BESIDE").is_ok_and(|v| v == "1") {
            // For a person who works in the same app. What they type there is written down.
            let theirs = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Proof"), w!("Theirs"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 680, 80, 320, 200, None, None, None, None)?;
            add(main, w!("BUTTON"), "Updates", BS_AUTO3STATE, UPDATES, (230, 164, 120, 22));
            add(theirs, w!("EDIT"), "", ES_AUTOHSCROLL | WS_BORDER.0 as i32, THEIRS, (16, 16, 240, 24));
        }
        log("ready", "", Value::Null);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                WM_KEYDOWN | WM_SYSKEYDOWN => log("key", "", json!(m.wParam.0)),
                WM_LBUTTONDOWN | WM_LBUTTONUP => log("mouse", "", json!({ "kind": if m.message == WM_LBUTTONDOWN { "down" } else { "up" }, "x": m.pt.x, "y": m.pt.y })),
                WM_MOUSEWHEEL => log("scroll", "", Value::Null),
                _ => {}
            }
            if m.message == WM_KEYDOWN && m.wParam.0 == 0x53 && GetKeyState(0x11) < 0 {
                told(APP.with_borrow(|a| a.main), SAVE, BN_CLICKED, HWND::default());
                continue;
            }
            // Tab and Return work as in any dialog.
            let top = APP.with_borrow(|a| if a.dialog.is_invalid() { a.main } else { a.dialog });
            if !IsDialogMessageW(top, &m).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    Ok(())
}
