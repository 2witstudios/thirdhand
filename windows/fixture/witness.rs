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
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, wp, lp) } }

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
            // Windows lets a program take the front only after a key; a lone Alt going up does nothing else.
            for _ in 0..50 {
                if GetForegroundWindow() == h { break }
                SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: KEYEVENTF_KEYUP, ..Default::default() } } }], size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(h);
                std::thread::sleep(Duration::from_millis(50));
            }
            std::thread::sleep(Duration::from_millis(400));
            say("typing");
            let (end, mut had, mut typed, mut away) = (Instant::now() + Duration::from_secs_f64(seconds), Instant::now(), String::new(), 0);
            while Instant::now() < end {
                let (at, exe) = front();
                let mine = at == h;
                if mine { had = Instant::now() } else { away += 1 }
                if mine || had.elapsed() < Duration::from_secs(1) && ["handfixture.exe", "chrome.exe"].contains(&exe.as_str()) {
                    let c = WORDS[typed.len() % WORDS.len()];
                    key(c.to_ascii_uppercase() as u16);
                    typed.push(c as char);
                }
                std::thread::sleep(Duration::from_secs_f64(if typed.len() % 16 == 15 { pause } else { gap }));
            }
            std::thread::sleep(Duration::from_millis(500));
            let mut b = vec![0u16; 4096];
            let n = SendMessageW(edit, WM_GETTEXT, Some(WPARAM(b.len())), Some(LPARAM(b.as_mut_ptr() as isize))).0 as usize;
            say(&format!("{{\"arrived\": {:?}, \"away\": {away}, \"typed\": {typed:?}}}", String::from_utf16_lossy(&b[..n])));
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
