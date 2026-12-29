//! The person's desktop and the keys that stop everything.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW};
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PWSTR;

use crate::{No, clock};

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

/// For the tests of a hosted machine, where nobody's hand is on the mouse: a made-up click counts as the
/// person's when it could go astray. The shipped program never calls this.
#[doc(hidden)]
pub fn made_up_clicks_are_theirs() {
    crate::clicks::MADE_UP_TOO.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// For the tests: whether apps are kept from coming forward just now.
#[doc(hidden)]
pub fn the_front_is_held() -> bool {
    crate::held::holds()
}

/// Whether this process is on a desktop. Services are not, and see nothing.
pub fn has_a_desktop() -> bool {
    let mut session = 0;
    // SAFETY: writes to a number of ours.
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.is_ok() && session != 0
}

/// How long Windows has to say whether the session is locked.
const SOON: Duration = Duration::from_secs(1);

/// Whether the person's session is locked, isn't the one in use, or that can't be told, or not in time.
pub fn is_locked() -> bool {
    static ASKED: Looks = Looks(AtomicUsize::new(0));
    let began = clock::now();
    let locked = ASKED.locked(says_locked, SOON);
    clock::trace(&format!("locked: {locked} after {:?}", clock::now().since(began)));
    locked
}

/// Nothing if things can be done on this computer now.
pub(crate) fn can_work() -> Result<(), No> {
    if is_locked() { Err(No::LOCKED) } else { Ok(()) }
}

/// How many of these looks have had no answer yet. One that never has keeps its thread, so there are only so many.
struct Looks(AtomicUsize);

impl Looks {
    const MOST: usize = 64;

    fn locked(&'static self, look: fn() -> bool, most: Duration) -> bool {
        let (tell, told) = channel();
        if self.0.fetch_add(1, Ordering::SeqCst) < Self::MOST {
            std::thread::spawn(move || {
                let _ = tell.send(look());
                self.0.fetch_sub(1, Ordering::SeqCst);
            });
        } else {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
        told.recv_timeout(most).unwrap_or(true)
    }
}

fn says_locked() -> bool {
    let (mut said, mut size) = (PWSTR::null(), 0);
    // SAFETY: Windows gives a buffer of this size, which is read only as far as it goes, and given back once.
    unsafe {
        let asked =
            WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut said, &mut size);
        let whole = asked.is_ok() && size as usize >= size_of::<WTSINFOEXW>();
        let info = whole.then(|| said.0.cast::<WTSINFOEXW>().read_unaligned());
        WTSFreeMemory(said.0.cast());
        !is_used(info)
    }
}

fn is_used(session: Option<WTSINFOEXW>) -> bool {
    // SAFETY: at this level Windows filled in this part, and all of it is numbers.
    session
        .filter(|s| s.Level == 1)
        .map(|s| unsafe { s.Data.WTSInfoExLevel1 })
        .is_some_and(|s| s.SessionState == WTSActive && s.SessionFlags == WTS_SESSIONSTATE_UNLOCK as i32)
}

/// This computer's name.
pub fn computer() -> String {
    let mut name = [0; 256];
    let mut size = name.len() as u32;
    // SAFETY: writes no more than the buffer's size, and says how much that was.
    let known = unsafe {
        GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(name.as_mut_ptr())), &mut size)
    };
    known.map_or_else(|_| "Windows".to_owned(), |()| String::from_utf16_lossy(&name[..size as usize]))
}

/// Ends this process at once. The ordinary way first cuts off the other threads, and hangs for good if
/// one of them held a lock.
pub fn end() -> ! {
    crate::held::let_go();
    // SAFETY: ends this very process.
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::exit(0)
}

#[cfg(test)]
#[path = "../tests/unit/person.rs"]
mod tests;
