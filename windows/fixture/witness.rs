//! Stands in for the person: types into its own window while an agent works behind it, then says what it typed and what arrived.
//! The Windows side of bench/witness. A person doesn't stop when their window loses the keyboard for a moment, so neither does
//! this; but it types nothing once an app that isn't ours is in front.
#![windows_subsystem = "windows"]
use std::io::Write;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PWSTR, w};

const WORDS: &[u8] = b"the quick brown fox jumps over the lazy dog ";
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // The window gets the keyboard when it comes to the front. Its field is what takes keys.
        if m == WM_SETFOCUS && let Ok(field) = GetWindow(h, GW_CHILD) { let _ = SetFocus(Some(field)); return LRESULT(0) }
        DefWindowProcW(h, m, wp, lp)
    }
}

fn front() -> (HWND, String) {
    unsafe {
        let h = GetForegroundWindow();
        let (mut pid, mut b, mut n) = (0, [0u16; 600], 600);
        GetWindowThreadProcessId(h, Some(&mut pid));
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_err() { n = 0 }
            let _ = CloseHandle(p);
        } else { n = 0 }
        (h, String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").to_lowercase())
    }
}
/// As a keyboard does: a key goes down and up, to whatever has the focus.
fn key(vk: u16) {
    let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16,
        dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32) };
}
/// Waits up to a second for something.
fn soon(there: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(1);
    while !there() { if Instant::now() > end { return false } std::thread::sleep(Duration::from_millis(10)) }
    true
}
fn held(edit: HWND) -> String {
    let mut b = vec![0u16; 4096];
    let n = unsafe { SendMessageW(edit, WM_GETTEXT, Some(WPARAM(b.len())), Some(LPARAM(b.as_mut_ptr() as isize))) }.0 as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Takes the front as a person does, with a click on the window: Windows allows that whatever is in front, and can refuse a
/// program that only asks. Then types a key, and is ready once it has arrived.
fn ready(h: HWND, edit: HWND) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    let lay = |over| unsafe { let _ = SetWindowPos(h, Some(over), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); };
    let mouse = |flags| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } };
    let focused = || unsafe {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetForegroundWindow() == h && GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g).is_ok() && g.hwndFocus == edit
    };
    while Instant::now() < end {
        lay(HWND_TOPMOST);
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(edit, &mut r);
            let _ = SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            // Never a click on anybody else's window.
            if WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }) == edit {
                SendInput(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32);
            }
        }
        let has = soon(focused);
        lay(HWND_NOTOPMOST);
        if !has { continue }
        key(b'X' as u16);
        let arrived = soon(|| held(edit) == "x");
        unsafe { SendMessageW(edit, WM_SETTEXT, None, Some(LPARAM(w!("").0 as isize))) };
        std::thread::sleep(Duration::from_millis(400));
        if arrived && focused() && held(edit).is_empty() { return true }
    }
    false
}
fn say(s: &str) { let mut o = std::io::stdout(); let _ = writeln!(o, "{s}"); let _ = o.flush(); }

fn main() {
    let a: Vec<f64> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let (seconds, gap, pause) = (a[0], a[1], a[2]);
    unsafe {
        let me = GetModuleHandleW(None).unwrap().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: w!("Witness"), ..Default::default() });
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Witness"), w!("Typing test"), WS_OVERLAPPED | WS_CAPTION | WS_VISIBLE, 520, 300, 440, 200, None, None, Some(me), None).unwrap();
        let field = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32), 0, 0, 420, 160, Some(h), None, Some(me), None).unwrap();
        let (win, edit) = (h.0 as isize, field.0 as isize);
        std::thread::spawn(move || {
            let (h, edit) = (HWND(win as _), HWND(edit as _));
            // Without the front it would type nothing, and that would look like a key that was lost.
            if !ready(h, edit) { say(&format!("in front: {}", front().1)); std::process::exit(1) }
            say("typing");
            let (end, mut had, mut typed, mut away) = (Instant::now() + Duration::from_secs_f64(seconds), Instant::now(), String::new(), 0);
            let mut others = Vec::new();
            while Instant::now() < end {
                let (at, exe) = front();
                let mine = at == h;
                if mine { had = Instant::now() } else { away += 1; if !others.contains(&exe) { others.push(exe.clone()) } }
                if mine || had.elapsed() < Duration::from_secs(1) && ["handfixture.exe", "chrome.exe"].contains(&exe.as_str()) {
                    let c = WORDS[typed.len() % WORDS.len()];
                    key(c.to_ascii_uppercase() as u16);
                    typed.push(c as char);
                }
                std::thread::sleep(Duration::from_secs_f64(if typed.len() % 16 == 15 { pause } else { gap }));
            }
            std::thread::sleep(Duration::from_millis(500));
            say(&format!("{{\"arrived\": {:?}, \"away\": {away}, \"front\": {others:?}, \"typed\": {typed:?}}}", held(edit)));
            std::process::exit(0)
        });
        let _ = SetFocus(Some(field));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_SETFOCUS || GetForegroundWindow() == h && GetFocus() != field { let _ = SetFocus(Some(field)); }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
