//! How the short-lived ones find or start the process that stays.

use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::{agent, exchange, place};

/// This copy's socket, for as long as the lock beside it is held.
pub struct Taken {
    /// Where they connect.
    pub listener: UnixListener,
    _lock: File,
}

/// Takes this copy's socket. Fails if another process of it already serves there.
pub fn take() -> Result<Taken, String> {
    let (folder, id) = (place::folder()?, place::id()?);
    let at = place::socket(&folder, &id);
    let why = |e: std::io::Error| format!("{}: {e}", at.display());
    // Somebody may just be looking whether it is held.
    let lock = until(Duration::from_secs(1), || lock(&at).transpose()).ok_or("it is already running")?;
    let lock = lock.map_err(why)?;
    // Whoever had it is gone, or it would still have the lock.
    let _ = std::fs::remove_file(&at);
    let listener = UnixListener::bind(&at).map_err(why)?;
    std::fs::set_permissions(&at, PermissionsExt::from_mode(0o600)).map_err(why)?;
    Ok(Taken { listener, _lock: lock })
}

/// The lock beside a socket, unless somebody holds it.
fn lock(socket: &Path) -> std::io::Result<Option<File>> {
    let mut open = OpenOptions::new();
    let open = open.create(true).truncate(false).write(true).mode(0o600);
    let lock = open.open(socket.with_extension("lock"))?;
    // SAFETY: the file is open.
    let held = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0;
    Ok(Some(lock).filter(|_| !held))
}

/// Whether a process stays, also one that can't be joined because its socket was taken away. Yes if that can't be told.
pub fn serves() -> bool {
    let at = place::folder().and_then(|folder| Ok(place::socket(&folder, &place::id()?)));
    !at.is_ok_and(|at| lock(&at).is_ok_and(|free| free.is_some()))
}

/// Joins the process that stays, if there is one.
pub fn connect() -> Result<Option<UnixStream>, String> {
    Ok(UnixStream::connect(place::socket(&place::folder()?, &place::id()?)).ok())
}

/// Has launchd start the process that stays. macOS then asks about thirdhand, not about whoever started this one.
fn start() -> Result<(), String> {
    if agent::launchctl(&["kickstart"])? {
        return Ok(());
    }
    // launchd doesn't know it: an exchange was cut off halfway. Whichever version is here is a whole one, and does this
    // itself: we may be the one that was here before.
    exchange::has(&place::app(), "register")?;
    let done = agent::launchctl(&["kickstart"])?;
    done.then_some(()).ok_or_else(|| "macOS didn't start its background process".to_owned())
}

/// Joins the process that stays, and has it started if there is none. While the app is being exchanged, only once that
/// is over.
pub fn join() -> Result<UnixStream, String> {
    if let Some(socket) = connect()? {
        return Ok(socket);
    }
    let _turn = exchange::turn()?;
    started()
}

/// The same for whoever exchanges the app.
pub fn started() -> Result<UnixStream, String> {
    if let Some(socket) = connect()? {
        return Ok(socket);
    }
    start()?;
    until(START, || connect().ok().flatten()).ok_or_else(|| "its background process didn't start".to_owned())
}

/// How long the process that stays may take to start, and an exchange to be over.
pub(crate) const START: Duration = Duration::from_secs(10);

/// Looks for something for as long as this. Nothing says that a socket is there, or that an exchange is over.
pub(crate) fn until<T>(limit: Duration, mut there: impl FnMut() -> Option<T>) -> Option<T> {
    let (_keep, never) = std::sync::mpsc::channel::<()>();
    let began = Instant::now();
    loop {
        if let Some(found) = there() {
            return Some(found);
        }
        if began.elapsed() > limit {
            return None;
        }
        let _ = never.recv_timeout(Duration::from_millis(25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_is_held_once() {
        let at = std::env::temp_dir().join(format!("thirdhand-lock-{}.sock", std::process::id()));
        let held = lock(&at).unwrap().unwrap();
        assert!(lock(&at).unwrap().is_none());
        drop(held);
        assert!(lock(&at).unwrap().is_some());
        std::fs::remove_file(at.with_extension("lock")).unwrap();
    }
}
