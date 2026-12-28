//! Exchanging thirdhand.app for a newer version, and going back to the one before. The app does it itself, since macOS
//! lets only programs of the same team change one.
//!
//! Whoever calls this has made sure that nothing is being done, and holds that until it is over.

use std::ffi::CString;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::signature::{self, Wanted};
use crate::socket::{START, until};
use crate::{agent, place};

type Said<T> = Result<T, String>;

/// The program in an app.
const PROGRAM: &str = "Contents/MacOS/thirdhand";
/// How long a version may take for what another has it do. The longest is ending the process that stays, after 15 s.
const PATIENCE: Duration = Duration::from_secs(30);

/// Held while the app is exchanged, so that nobody starts the old one in between.
pub struct Turn(#[expect(dead_code, reason = "it holds the lock")] File);

/// Whose turn it is. Waits up to ten seconds for another exchange, or for somebody who has the process that stays started.
pub fn turn() -> Said<Turn> {
    until(START, || take_turn().ok()).map_or_else(take_turn, Ok)
}

fn take_turn() -> Said<Turn> {
    let (folder, id) = (place::folder()?, place::id()?);
    let at = folder.join(format!("{id}.exchange"));
    let file = File::create(&at).map_err(|e| format!("{}: {e}", at.display()))?;
    // SAFETY: the file is open.
    match unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } {
        0 => Ok(Turn(file)),
        _ => Err("thirdhand is being updated".to_owned()),
    }
}

/// The three numbers of a version.
fn numbers(version: &str) -> Said<Vec<u32>> {
    let numbers: Vec<u32> = version.split('.').filter_map(|n| n.parse().ok()).collect();
    let whole = numbers.len() == 3 && version.split('.').count() == 3;
    whole.then_some(numbers).ok_or_else(|| format!("{version} isn't a version like 1.2.3"))
}

/// An app that may take this one's place.
#[derive(Debug)]
pub struct Next {
    at: PathBuf,
    /// Its version.
    pub version: String,
}

/// Looks whether this app is a newer thirdhand, of the same kind and by the same people.
pub fn newer(at: &Path, own: &str) -> Said<Next> {
    let next = checked(at)?;
    if numbers(&next.version)? <= numbers(own)? {
        return Err(format!("{} isn't newer than {own}, which is here", next.version));
    }
    Ok(next)
}

/// The version that was here before this one.
pub fn before() -> Said<Next> {
    let at = kept()?;
    if !at.exists() {
        return Err("no version from before is kept".to_owned());
    }
    checked(&at)
}

fn kept() -> Said<PathBuf> {
    Ok(place::before(&place::id()?)?.join("thirdhand.app"))
}

/// Refuses an app that is a link or has one in it: what is behind it would be somebody else's to exchange, whatever was
/// signed. Ours has none.
fn whole(at: &Path) -> Said<()> {
    let why = |e: std::io::Error| format!("{}: {e}", at.display());
    let about = std::fs::symlink_metadata(at).map_err(why)?;
    if about.is_dir() {
        return std::fs::read_dir(at)
            .map_err(why)?
            .try_for_each(|inside| whole(&inside.map_err(why)?.path()));
    }
    let own = about.is_file() && about.nlink() == 1;
    own.then_some(()).ok_or_else(|| format!("{} is a link", at.display()))
}

fn checked(at: &Path) -> Said<Next> {
    whole(at)?;
    let version = signature::app(at, &Wanted::another_of_this()?);
    let version = version.map_err(|why| format!("{} can't take this one's place: {why}", at.display()))?;
    numbers(&version)?;
    Ok(Next { at: at.to_owned(), version })
}

/// Lets two apps change places, in one step: there is an app in both places all the time.
fn swap(a: &Path, b: &Path) -> Said<()> {
    let name = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string());
    let (from, to) = (name(a)?, name(b)?);
    // SAFETY: both end with a zero.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } == 0 {
        return Ok(());
    }
    Err(format!("{} couldn't be exchanged: {}", a.display(), std::io::Error::last_os_error()))
}

/// Puts the next app on the disk itself. Before anything is stopped, since it can take a while.
pub fn settle(next: &Next) -> Said<()> {
    write(&next.at).map_err(|e| format!("the new version couldn't be put on the disk: {e}"))
}

/// Waits until all of an app is on the disk itself. Should the Mac go off right after the exchange, the disk could otherwise
/// know that it happened, and not yet what is in the new app.
fn write(at: &Path) -> std::io::Result<()> {
    if at.is_dir() {
        for inside in std::fs::read_dir(at)? {
            write(&inside?.path())?;
        }
    }
    File::open(at)?.sync_all()
}

/// Has the program that is in the app now do something, and gives what it said. One that takes too long is ended.
pub(crate) fn has(app: &Path, what: &str) -> Said<String> {
    let mut program = Command::new(app.join(PROGRAM));
    let program = program.arg(what).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = program.spawn().map_err(|e| e.to_string())?;
    if until(PATIENCE, || child.try_wait().transpose()).is_none() {
        let _ = child.kill().and_then(|()| child.wait());
        return Err(format!("it took longer than {} s for `{what}`", PATIENCE.as_secs()));
    }
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if done.status.success() { Ok(text(&done.stdout)) } else { Err(text(&done.stderr)) }
}

/// Puts the next app in this one's place, and keeps this one. If the next one doesn't start, this one comes back by
/// itself, and the error says so. Not after `by`: until then the process that stays begins nothing.
pub fn exchange(next: &Next, own: &str, by: Instant, _turn: &Turn) -> Said<()> {
    let (app, kept) = (place::app(), kept()?);
    place::placed(&app)?;
    if Instant::now() > by {
        return Err("it took too long, so nothing was changed; try again".to_owned());
    }
    agent::unregister()?;
    if let Err(why) = swap(&app, &next.at) {
        agent::register()?;
        return Err(why);
    }
    // From here on the program that runs this is in the other place. It is kept at once: if this is killed now, going back
    // still leads to it. The one that was kept so far waits until the next one has started.
    let older = kept.with_extension("older");
    let moves = next.at != kept;
    if moves {
        let _ = std::fs::remove_dir_all(&older);
        let _ = std::fs::rename(&kept, &older);
    }
    let moved = if moves { std::fs::rename(&next.at, &kept) } else { Ok(()) };
    let known = place::placed(&app).and_then(|()| checked(&app)).and_then(|there| {
        let same = there.version == next.version;
        same.then_some(()).ok_or_else(|| "it was exchanged for another one meanwhile".to_owned())
    });
    // Nothing of an app that wasn't accepted may run, not even to end it.
    let accepted = known.is_ok();
    let starts = known.and_then(|()| {
        has(&app, "register")?;
        let says = has(&app, "running")?;
        if says == next.version { Ok(()) } else { Err(format!("it says that it is {says}")) }
    });
    if let Err(why) = starts {
        if accepted {
            let _ = has(&app, "unregister");
        }
        swap(&app, if moved.is_ok() { &kept } else { &next.at })?;
        if moves {
            let _ = std::fs::remove_dir_all(&kept);
            let _ = std::fs::rename(&older, &kept);
        }
        let _ = place::folder().and_then(|f| Ok(std::fs::write(place::news(&f, &place::id()?), "")));
        // The other one may not have been able to.
        let again = has(&app, "unregister").and_then(|_| has(&app, "register"));
        let again =
            again.map_or_else(|why| format!(". That one isn't registered yet: {why}"), |_| String::new());
        return Err(format!(
            "thirdhand {} didn't start, so it went back to {own} by itself: {why}{again}",
            next.version
        ));
    }
    let _ = std::fs::remove_dir_all(&older);
    moved.map_err(|e| {
        format!("thirdhand {} is here, but the version before couldn't be kept: {e}", next.version)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_go_by_their_numbers() {
        let newer = |a: &str, b: &str| numbers(a).unwrap() > numbers(b).unwrap();
        assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.0") && !newer("0.2.0", "0.2.0"));
        for odd in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "v1.2.3"] {
            assert!(numbers(odd).is_err(), "{odd}");
        }
    }

    #[test]
    fn an_app_with_a_link_is_refused() {
        let folder = std::env::temp_dir().join(format!("thirdhand-links-{}", std::process::id()));
        let app = folder.join("a.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/one"), "").unwrap();
        whole(&app).unwrap();
        for (link, to) in [(folder.join("b.app"), &app), (app.join("Contents/two"), &folder.join("none"))] {
            std::os::unix::fs::symlink(to, &link).unwrap();
            assert!(whole(&link).unwrap_err().ends_with("is a link"));
        }
        assert!(whole(&app).is_err());
        std::fs::remove_file(app.join("Contents/two")).unwrap();
        // The same file under another name, which somebody could go on writing to.
        std::fs::hard_link(app.join("Contents/one"), folder.join("theirs")).unwrap();
        assert!(whole(&app).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn two_folders_change_places_or_nothing_happens() {
        let folder = std::env::temp_dir().join(format!("thirdhand-swap-{}", std::process::id()));
        let (a, b) = (folder.join("a.app"), folder.join("b.app"));
        for at in [&a, &b] {
            std::fs::create_dir_all(at).unwrap();
            std::fs::write(at.join("name"), at.file_name().unwrap().as_encoded_bytes()).unwrap();
        }
        let name = |at: &Path| std::fs::read_to_string(at.join("name")).unwrap();
        swap(&a, &b).unwrap();
        assert_eq!((name(&a), name(&b)), ("b.app".into(), "a.app".into()));
        assert!(swap(&a, &folder.join("none.app")).is_err());
        assert_eq!(name(&a), "b.app");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
