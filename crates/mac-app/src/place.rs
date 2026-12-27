//! Which copy this is, and where its things are. A test copy has an identifier of its own, and with it a launch
//! agent, a socket and a permission of its own. Only the person's stop is for all copies.

use std::ffi::{CStr, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use objc2_foundation::NSBundle;

/// The identifier of the app this program is in. It is part of what was signed.
pub fn id() -> Result<String, String> {
    let id = NSBundle::mainBundle().bundleIdentifier();
    id.map(|id| id.to_string()).ok_or_else(|| "this program has to be inside thirdhand.app".to_owned())
}

/// The home from the person's account. `HOME` could be anything: an agent can set it for what it starts, and with
/// `launchctl setenv` for what launchd starts too.
fn home() -> Option<PathBuf> {
    // SAFETY: every field of this struct may be zero.
    let mut found: libc::passwd = unsafe { std::mem::zeroed() };
    let mut text = vec![0; 4096];
    let mut one = std::ptr::null_mut();
    // SAFETY: all of these outlive the call, and the length is the buffer's.
    let said =
        unsafe { libc::getpwuid_r(libc::getuid(), &mut found, text.as_mut_ptr(), text.len(), &mut one) };
    if said != 0 || one.is_null() || found.pw_dir.is_null() {
        return None;
    }
    // SAFETY: it points into `text`, which is still there, and ends with a zero.
    let dir = unsafe { CStr::from_ptr(found.pw_dir) };
    Some(PathBuf::from(OsStr::from_bytes(dir.to_bytes()))).filter(|d| d.is_absolute())
}

/// The folder that all copies share. Nobody else on this computer may look into it.
pub fn folder() -> Result<PathBuf, String> {
    let at = home().ok_or("this account has no home folder")?.join(".thirdhand");
    let made = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&at);
    made.map_err(|e| format!("{}: {e}", at.display()))?;
    Ok(at)
}

/// There while the person has stopped everything.
pub fn note(folder: &Path) -> PathBuf {
    folder.join("stopped")
}

/// Where this copy is joined.
pub fn socket(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.sock"))
}
