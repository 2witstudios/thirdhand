//! Asking the person. A task dialog on its own thread, above other windows but never taking the keyboard.
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, w};

const NO: i32 = 100;
const YES: i32 = 101;
struct Watch<'a> { began: Instant, ended: &'a dyn Fn() -> bool, ready: bool }

extern "system" fn event(h: HWND, what: TASKDIALOG_NOTIFICATIONS, _: WPARAM, _: LPARAM, data: isize) -> HRESULT {
    let w = unsafe { &mut *(data as *mut Watch) };
    let tell = |m: TASKDIALOG_MESSAGES, a: i32, b: isize| unsafe { SendMessageW(h, m.0 as u32, Some(WPARAM(a as usize)), Some(LPARAM(b))) };
    if what == TDN_CREATED {
        unsafe {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING);
        }
        tell(TDM_ENABLE_BUTTON, YES, 0);
    } else if what == TDN_TIMER {
        // A click or key already under way when it appeared must not be an answer.
        if !w.ready && w.began.elapsed() > Duration::from_millis(700) { w.ready = true; tell(TDM_ENABLE_BUTTON, YES, 1); }
        if w.began.elapsed() > Duration::from_secs(60) || (w.ended)() { tell(TDM_CLICK_BUTTON, NO, 0); }
    }
    S_OK
}

/// No answer in a minute is a no, and so is `ended` turning true.
pub fn confirm(title: &str, text: &str, ended: &dyn Fn() -> bool) -> bool {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    if ended() { return false }
    let (title, text, yes, no) = (HSTRING::from(title), HSTRING::from(text), HSTRING::from("Allow"), HSTRING::from("Don’t Allow"));
    let buttons = [TASKDIALOG_BUTTON { nButtonID: NO, pszButtonText: PCWSTR(no.as_ptr()) }, TASKDIALOG_BUTTON { nButtonID: YES, pszButtonText: PCWSTR(yes.as_ptr()) }];
    let mut watch = Watch { began: Instant::now(), ended, ready: false };
    let mut c = TASKDIALOGCONFIG { cbSize: size_of::<TASKDIALOGCONFIG>() as u32, dwFlags: TDF_CALLBACK_TIMER | TDF_ALLOW_DIALOG_CANCELLATION, pszWindowTitle: w!("thirdhand"),
        pszMainInstruction: PCWSTR(title.as_ptr()), pszContent: PCWSTR(text.as_ptr()), cButtons: 2, pButtons: buttons.as_ptr(), nDefaultButton: NO, pfCallback: Some(event),
        lpCallbackData: &raw mut watch as isize, ..Default::default() };
    c.Anonymous1.pszMainIcon = TD_WARNING_ICON;
    let mut answer = 0;
    unsafe { TaskDialogIndirect(&c, Some(&mut answer), None, None) }.is_ok() && answer == YES
}
