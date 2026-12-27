//! Being without the permission to use other apps (Accessibility), whoever started this program. macOS counts a program
//! under whoever is answerable for it, and that is often the app that started it.
//!
//! Apple documents neither of the two functions this rests on, though Qt and LLDB use the second. If one is gone or does
//! nothing, the last check still holds: a program that has the permission ends.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::ptr::null_mut;

/// Set for the second start, so that there is no third.
const AGAIN: &CStr = c"THIRDHAND_CUT_LOOSE";

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

fn find(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: the name ends with a zero.
    Some(unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }).filter(|f| !f.is_null())
}

/// Whether macOS counts this process under itself. No, if that can't be told.
fn counts_for_itself() -> bool {
    let Some(f) = find(c"responsibility_get_pid_responsible_for_pid") else { return false };
    // SAFETY: a process number in, a process number out.
    unsafe {
        let f: unsafe extern "C" fn(libc::pid_t) -> libc::pid_t = std::mem::transmute(f);
        f(libc::getpid()) == libc::getpid()
    }
}

/// Starts this program again in the same process, with all that is open, and answerable for itself. Comes back only
/// if that couldn't be done.
fn start_again() {
    let Some(disclaim) = find(c"responsibility_spawnattrs_setdisclaim") else { return };
    let Ok(program) = std::env::current_exe() else { return };
    let Ok(program) = CString::new(program.as_os_str().as_bytes()) else { return };
    let args: Vec<CString> = std::env::args_os().filter_map(|a| CString::new(a.into_vec()).ok()).collect();
    let mut args: Vec<*mut c_char> = args.iter().map(|a| a.as_ptr().cast_mut()).collect();
    args.push(null_mut());
    unsafe extern "C" {
        static environ: *const *mut c_char;
    }
    // SAFETY: nothing else runs in this process yet, so nobody reads the environment meanwhile. All that is pointed to
    // outlives the calls, and the lists end with a null.
    unsafe {
        let disclaim: unsafe extern "C" fn(*mut libc::posix_spawnattr_t, c_int) -> c_int =
            std::mem::transmute(disclaim);
        let mut how = null_mut();
        if libc::posix_spawnattr_init(&mut how) != 0 {
            return;
        }
        let flags = libc::POSIX_SPAWN_SETEXEC as libc::c_short;
        if libc::posix_spawnattr_setflags(&mut how, flags) == 0 && disclaim(&mut how, 1) == 0 {
            libc::setenv(AGAIN.as_ptr(), c"1".as_ptr(), 1);
            libc::posix_spawn(null_mut(), program.as_ptr(), std::ptr::null(), &how, args.as_ptr(), environ);
        }
        libc::posix_spawnattr_destroy(&mut how);
    }
}

/// Sees to it that this program can't use other apps, or says that it can. First of all in `main`, before any thread and
/// before a secret is read. It may start the program again from the beginning, once.
pub fn without_permission() -> Result<(), String> {
    // SAFETY: the name ends with a zero, and nothing else runs yet.
    let first = unsafe { libc::getenv(AGAIN.as_ptr()) }.is_null();
    if first && !counts_for_itself() {
        start_again();
    }
    // SAFETY: it takes nothing, and only gives a yes or no.
    if unsafe { AXIsProcessTrusted() } != 0 {
        return Err("macOS lets this program use other apps, by the permission of the app that started it or by one of \
                    its own. It must not have that, so it ends."
            .to_owned());
    }
    Ok(())
}
