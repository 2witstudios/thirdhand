//! How the short-lived ones find or start the process that stays.

use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};
use std::time::Duration;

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
    let mut open = OpenOptions::new();
    let lock = open.create(true).truncate(false).write(true).mode(0o600).open(at.with_extension("lock"));
    let lock = lock.map_err(why)?;
    // SAFETY: the file is open.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("it is already running".to_owned());
    }
    // Whoever had it is gone, or it would still have the lock.
    let _ = std::fs::remove_file(&at);
    let listener = UnixListener::bind(&at).map_err(why)?;
    std::fs::set_permissions(&at, PermissionsExt::from_mode(0o600)).map_err(why)?;
    Ok(Taken { listener, _lock: lock })
}

/// Joins the process that stays, if there is one.
pub fn connect() -> Result<Option<UnixStream>, String> {
    Ok(UnixStream::connect(place::socket(&place::folder()?, &place::id()?)).ok())
}

/// Has launchd start the process that stays. macOS then asks about thirdhand, not about whoever started this one.
fn start() -> Result<(), String> {
    // SAFETY: it only gives a number.
    let job = format!("gui/{}/{}", unsafe { libc::getuid() }, place::id()?);
    let kick = || {
        let mut launchctl = Command::new("/bin/launchctl");
        let done = launchctl.args(["kickstart", &job]).stdin(Stdio::null()).output();
        done.is_ok_and(|done| done.status.success())
    };
    if kick() {
        return Ok(());
    }
    // launchd doesn't know it: an exchange was cut off halfway. Whichever version is here is a whole one.
    agent::register()?;
    if kick() { Ok(()) } else { Err("macOS didn't start its background process".to_owned()) }
}

/// Joins the process that stays, and has it started if there is none. While the app is being exchanged, only once that
/// is over.
pub fn join() -> Result<UnixStream, String> {
    if let Some(socket) = connect()? {
        return Ok(socket);
    }
    let mut turn = exchange::turn();
    for _ in 0..TRIES {
        if turn.is_ok() {
            break;
        }
        pause();
        turn = exchange::turn();
    }
    let _turn = turn?;
    started()
}

/// The same for whoever exchanges the app.
pub fn started() -> Result<UnixStream, String> {
    if let Some(socket) = connect()? {
        return Ok(socket);
    }
    start()?;
    for _ in 0..TRIES {
        pause();
        if let Some(socket) = connect()? {
            return Ok(socket);
        }
    }
    Err("its background process didn't start".to_owned())
}

/// Ten seconds of pauses.
const TRIES: u32 = 400;

/// Nothing says that a socket is there, or that an exchange is over.
fn pause() {
    let (_keep, never) = std::sync::mpsc::channel::<()>();
    let _ = never.recv_timeout(Duration::from_millis(25));
}
