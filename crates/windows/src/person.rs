//! The person's desktop and the keys that stop everything.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HANDLE, WIN32_ERROR};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_ANY, RegGetValueW};
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW};
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PWSTR, w};

use crate::{No, clock};

/// The keys that stop everything, the first that no other app has. None with Pause: with Control held Windows calls it another key.
const KEYS: [(HOT_KEY_MODIFIERS, VIRTUAL_KEY); 2] = [
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0), VK_ESCAPE),
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0), VK_ESCAPE),
];
/// Which of them this process has, once it has tried.
static OURS: OnceLock<Option<usize>> = OnceLock::new();

/// Takes one of them for this thread. With `MOD_NOREPEAT` Windows counts it as another key, so it has to be free without that first.
fn take() -> Option<usize> {
    // SAFETY: the key belongs to this thread, and so does the one that is let go.
    let free = |held, key: VIRTUAL_KEY| unsafe {
        let _ = UnregisterHotKey(None, 1);
        RegisterHotKey(None, 1, held, key.0.into()).is_ok()
    };
    KEYS.iter().position(|(held, key)| free(*held, *key) && free(*held | MOD_NOREPEAT, *key))
}

/// What the person has to know if Ctrl+Alt+Escape doesn't stop agents. Waits until [`stop_key`] has tried.
pub fn lost_key() -> Option<&'static str> {
    lost(*OURS.wait())
}

fn lost(ours: Option<usize>) -> Option<&'static str> {
    match ours {
        Some(0) => None,
        Some(_) => Some(
            "Ctrl+Alt+Escape doesn't work, because another app has it. Press Ctrl+Alt+Shift+Escape to stop agents.",
        ),
        None => Some(
            "Ctrl+Alt+Escape doesn't work, because another app has it. To stop agents, click thirdhand's icon beside the clock, maybe under the arrow there, then “Stop agents”.",
        ),
    }
}

/// Calls `stop` each time the person presses the stop key, on this thread, for as long as the process
/// lives.
pub fn stop_key(stop: impl Fn()) {
    let _ = OURS.set(take());
    // SAFETY: the messages belong to this thread, and the message lives here.
    unsafe {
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

/// Why nothing can be done here now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shut {
    /// The session is locked, isn't the one in use, or nobody can tell.
    Locked,
    /// A screen saver runs, and asks for the password afterwards.
    Saver,
    /// One runs that anybody can end: an open computer, on which keys go to the screen saver and nothing is in front.
    Open,
    /// Windows' own, such as its question for an administrator. It is there for a moment after a lock too.
    Screen,
}

/// How long Windows has to say so.
const SOON: Duration = Duration::from_secs(1);

fn shut() -> Option<Shut> {
    static ASKED: Looks = Looks(AtomicUsize::new(0));
    let began = clock::now();
    let shut = ASKED.shut(looks, SOON);
    clock::trace(&format!("shut: {shut:?} after {:?}", clock::now().since(began)));
    shut
}

/// Whether the person can't be here: locked, a screen saver, or the session can't tell in time. An unreadable desktop isn't that.
pub fn is_locked() -> bool {
    matches!(shut(), Some(Shut::Locked | Shut::Saver))
}

/// Nothing if things can be done on this computer now, those too that need the front or a real key if this one `needs_front`.
pub(crate) fn can_work(needs_front: bool) -> Result<(), No> {
    shut().filter(|shut| needs_front || *shut != Shut::Open).map_or(Ok(()), |shut| {
        Err(No::Cannot(match shut {
            Shut::Open => {
                "A screen saver is running, so no key and nothing that needs the front reaches the app. Nothing was done. Do it another way, or once the screen saver has ended. The person can turn it off in Windows' screen saver settings."
            }
            Shut::Locked => {
                "The computer is locked. Nothing is done until it is unlocked. So that it stays unlocked while nobody is there, the person can change when Windows asks them to sign in again, in its sign-in options."
            }
            Shut::Saver => {
                "A screen saver that asks for the password is running. Nothing is done until somebody has ended it. With one that asks for no password this would go on: the person can change that in Windows' screen saver settings."
            }
            Shut::Screen => {
                "Windows is showing a screen of its own. This step can't be done until it is gone."
            }
        }))
    })
}

/// How many of these looks have had no answer yet. One that never has keeps its thread, so there are only so many.
struct Looks(AtomicUsize);

impl Looks {
    const MOST: usize = 64;

    fn shut(&'static self, look: fn() -> Option<Shut>, most: Duration) -> Option<Shut> {
        let (tell, told) = channel();
        if self.0.fetch_add(1, Ordering::SeqCst) < Self::MOST {
            std::thread::spawn(move || {
                let _ = tell.send(look());
                self.0.fetch_sub(1, Ordering::SeqCst);
            });
        } else {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
        told.recv_timeout(most).unwrap_or(Some(Shut::Locked))
    }
}

fn looks() -> Option<Shut> {
    let (mut said, mut size) = (PWSTR::null(), 0);
    // SAFETY: Windows gives a buffer of this size, which is read only as far as it goes, and given back once.
    let info = unsafe {
        let asked =
            WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut said, &mut size);
        let whole = asked.is_ok() && size as usize >= size_of::<WTSINFOEXW>();
        let info = whole.then(|| said.0.cast::<WTSINFOEXW>().read_unaligned());
        WTSFreeMemory(said.0.cast());
        info
    };
    if is_used(info) { on(desktop().as_deref(), wants_password) } else { Some(Shut::Locked) }
}

/// Whether the screen saver asks for the password as it ends. Until then Windows says that the session isn't locked. It does
/// if that can't be told.
fn wants_password() -> bool {
    let (mut wants, how) = (BOOL(1), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    // SAFETY: writes to a number of ours.
    let told =
        unsafe { SystemParametersInfoW(SPI_GETSCREENSAVESECURE, 0, Some((&raw mut wants).cast()), how) };
    told.is_err() || wants.as_bool() || ruled()
}

/// Whether a rule of their employer's may want it. Windows goes by that, and leaves it out of the answer above.
fn ruled() -> bool {
    let (place, name) =
        (w!("Software\\Policies\\Microsoft\\Windows\\Control Panel\\Desktop"), w!("ScreenSaverIsSecure"));
    let mut value = [0_u8; 64];
    let mut size = value.len() as u32;
    // SAFETY: writes no more than the buffer's size, and says how much that was.
    let read = unsafe {
        let into = Some(value.as_mut_ptr().cast());
        RegGetValueW(HKEY_CURRENT_USER, place, name, RRF_RT_ANY, None, into, Some(&mut size))
    };
    is_on(read, value.get(..size as usize))
}

/// Off as a text or as a number, or no rule at all.
fn is_on(read: WIN32_ERROR, value: Option<&[u8]>) -> bool {
    let off = || value.is_some_and(|value| value.iter().all(|byte| [0, b'0'].contains(byte)));
    read != ERROR_FILE_NOT_FOUND && !(read.is_ok() && off())
}

/// The desktop that takes the keys. Windows lets nobody open those of its own screens.
fn desktop() -> Option<String> {
    let mut name = [0_u16; 64];
    // SAFETY: writes no more than the buffer's size, and the desktop is closed again.
    let read = unsafe {
        let open = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS).ok()?;
        let (into, size) = (Some(name.as_mut_ptr().cast()), size_of_val(&name) as u32);
        let read = GetUserObjectInformationW(HANDLE(open.0), UOI_NAME, into, size, None);
        let _ = CloseDesktop(open);
        read
    };
    read.ok()?;
    Some(String::from_utf16_lossy(name.split(|c| *c == 0).next()?))
}

fn on(desktop: Option<&str>, wants_password: fn() -> bool) -> Option<Shut> {
    match desktop {
        Some("Default") => None,
        Some("Screen-saver") => Some(if wants_password() { Shut::Saver } else { Shut::Open }),
        _ => Some(Shut::Screen),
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

/// Once this copy is the one that serves.
pub fn begins() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(crate::preview::begins);
}

/// Ends this process at once. The ordinary way first cuts off the other threads, and hangs for good if
/// one of them held a lock.
pub fn end() -> ! {
    crate::held::let_go();
    crate::preview::ends();
    crate::icon::hide();
    // SAFETY: ends this very process.
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::exit(0)
}

#[cfg(test)]
#[path = "../tests/unit/person.rs"]
mod tests;
