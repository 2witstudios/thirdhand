//! The launch agent: launchd starts the process that stays from this app, when it is first asked for.

use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

use block2::RcBlock;
use objc2_foundation::{NSError, NSString};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::{place, socket};

fn service() -> Result<objc2::rc::Retained<SMAppService>, String> {
    let name = NSString::from_str(&format!("{}.plist", place::id()?));
    // SAFETY: it takes the name of a file in this app.
    Ok(unsafe { SMAppService::agentServiceWithPlistName(&name) })
}

/// Has launchd know this app's agent. Again after each change of the app, or it may not start.
pub fn register() -> Result<(), String> {
    place::placed(&place::app())?;
    let service = service()?;
    // SAFETY: neither takes anything.
    let (said, status) = unsafe { (service.registerAndReturnError(), service.status()) };
    if status == SMAppServiceStatus::RequiresApproval {
        return Err("macOS doesn't let it start. In System Settings, General, Login Items & Extensions, allow Third Hand \
                    in the background"
            .to_owned());
    }
    said.map_err(|e| format!("macOS doesn't take the launch agent: {}", e.localizedDescription()))
}

/// Has launchd end the process that stays and forget the agent. True once it has ended.
pub fn unregister() -> Result<(), String> {
    let service = service()?;
    // SAFETY: it takes nothing.
    if unsafe { service.status() } == SMAppServiceStatus::NotRegistered {
        return Ok(());
    }
    let (tell, told) = channel();
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: it is null or an error that lives for the call.
        let _ = tell.send(unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string()));
    });
    // SAFETY: the block owns all it has, and may be called on any thread.
    unsafe { service.unregisterWithCompletionHandler(&done) };
    // It has 10 s to end, by the agent's own file.
    match told.recv_timeout(Duration::from_secs(15)) {
        Ok(None) => Ok(()),
        Ok(Some(why)) => Err(format!("macOS doesn't let go of the launch agent: {why}")),
        Err(_) => Err("the process that runs didn't end".to_owned()),
    }
}

/// Has launchd do something with the agent. False if it didn't.
pub(crate) fn launchctl(what: &[&str]) -> Result<bool, String> {
    // SAFETY: it only gives a number.
    let job = format!("gui/{}/{}", unsafe { libc::getuid() }, place::id()?);
    let done = Command::new("/bin/launchctl").args(what).arg(job).stdin(Stdio::null()).output();
    Ok(done.is_ok_and(|done| done.status.success()))
}

/// Ends the process that stays when it can't be asked to: first so that it leaves everything as the person had it, then at
/// once. It begins again when it is next needed.
pub fn end() -> Result<(), String> {
    launchctl(&["kill", "SIGTERM"])?;
    ended(7).or_else(|_| launchctl(&["kill", "SIGKILL"]).and_then(|_| ended(3)))
}

/// Waits until no process stays any more, for so many seconds at most.
pub fn ended(seconds: u64) -> Result<(), String> {
    let ended = socket::until(Duration::from_secs(seconds), || (!socket::serves()).then_some(()));
    ended.ok_or_else(|| "thirdhand still runs, or was just started again; try once more".to_owned())
}
