//! The person: the window that asks them, and the keys that stop everything.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, S_OK, WPARAM};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, w};

const NO: i32 = 100;
const YES: i32 = 101;
/// A click or key already on its way as the window appears must not be an answer.
const NOT_YET: Duration = Duration::from_millis(700);

struct Watch<'a> {
    began: Instant,
    over: &'a dyn Fn() -> bool,
    ready: bool,
}

extern "system" fn event(
    window: HWND,
    what: TASKDIALOG_NOTIFICATIONS,
    _: WPARAM,
    _: LPARAM,
    data: isize,
) -> HRESULT {
    let tell = |m: TASKDIALOG_MESSAGES, button: i32, on: isize| -> LRESULT {
        // SAFETY: carries numbers, to the window that is calling.
        unsafe { SendMessageW(window, m.0 as u32, Some(WPARAM(button as usize)), Some(LPARAM(on))) }
    };
    if what == TDN_CREATED {
        // SAFETY: takes a handle and numbers.
        unsafe {
            // Above the others, but the keyboard stays where it is.
            let still = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, still);
            let _ = MessageBeep(MB_ICONWARNING);
        }
        tell(TDM_ENABLE_BUTTON, YES, 0);
    } else if what == TDN_TIMER {
        // SAFETY: what `confirm` passed, which waits for the window to close. Only this thread uses it.
        let watch = unsafe { &mut *(data as *mut Watch<'_>) };
        if !watch.ready && watch.began.elapsed() > NOT_YET {
            watch.ready = true;
            tell(TDM_ENABLE_BUTTON, YES, 1);
        }
        if (watch.over)() {
            tell(TDM_CLICK_BUTTON, NO, 0);
        }
    }
    S_OK
}

/// Asks the person, and is true only if they clicked Allow. Closes when `over` is true. One at a time.
pub fn confirm(heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = crate::lock(&ONE);
    if over() {
        return false;
    }
    let (heading, words) = (HSTRING::from(heading), HSTRING::from(words));
    let button = |id, words: PCWSTR| TASKDIALOG_BUTTON { nButtonID: id, pszButtonText: words };
    let buttons = [button(NO, w!("Don’t Allow")), button(YES, w!("Allow"))];
    let mut watch = Watch { began: Instant::now(), over, ready: false };
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_CALLBACK_TIMER | TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: w!("thirdhand"),
        pszMainInstruction: PCWSTR(heading.as_ptr()),
        pszContent: PCWSTR(words.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: NO,
        pfCallback: Some(event),
        lpCallbackData: &raw mut watch as isize,
        ..Default::default()
    };
    config.Anonymous1.pszMainIcon = TD_WARNING_ICON;
    let mut answer = 0;
    // SAFETY: everything the structure points at outlives the call, which ends with the window.
    let asked = unsafe { TaskDialogIndirect(&config, Some(&mut answer), None, None) };
    asked.is_ok() && answer == YES
}

/// The keys that stop everything, the first that no other app has.
const KEYS: [(HOT_KEY_MODIFIERS, VIRTUAL_KEY); 3] = [
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0), VK_ESCAPE),
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0), VK_ESCAPE),
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0), VK_PAUSE),
];

/// Calls `stop` each time the person presses the stop key, on this thread, for as long as the process
/// lives.
pub fn stop_key(stop: impl Fn()) {
    // SAFETY: the keys and the messages belong to this thread, and the message lives here.
    unsafe {
        for (held, key) in KEYS {
            if RegisterHotKey(None, 1, held | MOD_NOREPEAT, key.0.into()).is_ok() {
                break;
            }
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_HOTKEY {
                stop();
                let _ = MessageBeep(MB_ICONHAND);
            }
            DispatchMessageW(&m);
        }
    }
}

/// Whether this process is on a desktop. Services are not, and see nothing.
pub fn has_a_desktop() -> bool {
    let mut session = 0;
    // SAFETY: writes to a number of ours.
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.is_ok() && session != 0
}

/// Ends this process at once. The ordinary way first cuts off the other threads, and hangs for good if
/// one of them held a lock.
pub fn end() -> ! {
    // SAFETY: ends this very process.
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::exit(0)
}
