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

/// There if an update went back by itself: the next one to start tells its first agent. Nothing in it is read, since any
/// program can write it.
pub fn news(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.news"))
}

/// The app this program is in.
pub fn app() -> PathBuf {
    PathBuf::from(NSBundle::mainBundle().bundlePath().to_string())
}

/// Refuses an app that isn't in Applications itself. Behind a link it would be in somebody's folder, who could exchange it.
pub fn placed(app: &Path) -> Result<(), String> {
    let there = app.parent() == Some(Path::new("/Applications"));
    let there = there && app.canonicalize().is_ok_and(|real| real == app);
    there.then_some(()).ok_or_else(|| format!("move {} into /Applications first", app.display()))
}

/// Where the version before this one is kept.
pub fn before(id: &str) -> Result<PathBuf, String> {
    let library = home().ok_or("this account has no home folder")?.join("Library/Application Support");
    let at = library.join("thirdhand").join(id);
    std::fs::create_dir_all(&at).map_err(|e| format!("{}: {e}", at.display()))?;
    Ok(at)
}

/// The app that people use.
const STABLE: &str = "dev.purepoint.thirdhand";
/// The one that is tried out beside it.
const TEST: &str = "dev.purepoint.thirdhand.test";

/// The note of this copy, there while the person has stopped it, and those of the others.
pub fn notes(folder: &Path, id: &str) -> (PathBuf, Vec<PathBuf>) {
    // The stable one's is where the prototype had it, so that a stop outlives the change from one to the other.
    let note =
        |id: &str| folder.join(if id == STABLE { "stopped".to_owned() } else { format!("{id}.stopped") });
    (note(id), [STABLE, TEST].into_iter().filter(|other| *other != id).map(note).collect())
}

/// Writes a note as a new file in its place. The folder changes with that, so a running copy looks.
pub fn write(note: &Path) -> std::io::Result<()> {
    let new = note.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&new, "")?;
    std::fs::rename(&new, note).inspect_err(|_| drop(std::fs::remove_file(&new)))
}

/// Where this copy is joined.
pub fn socket(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.sock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_in_applications_itself_or_refused() {
        for elsewhere in ["/tmp/thirdhand.app", "/Applications/Utilities/a.app", "/Applications/none.app"] {
            assert!(placed(Path::new(elsewhere)).is_err(), "{elsewhere}");
        }
    }

    #[test]
    fn a_note_that_is_written_again_is_a_new_file() {
        use std::os::unix::fs::MetadataExt;
        let folder = std::env::temp_dir().join(format!("thirdhand-note-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let note = folder.join("dev.purepoint.thirdhand.test.stopped");
        let file = || note.metadata().unwrap().ino();
        std::fs::write(&note, "").unwrap();
        let first = file();
        write(&note).unwrap();
        assert_ne!(file(), first);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn each_copy_has_a_note_and_knows_the_others() {
        let notes = |id| notes(Path::new("/f"), id);
        let (stable, test) = (Path::new("/f/stopped"), Path::new("/f/dev.purepoint.thirdhand.test.stopped"));
        assert_eq!(notes(STABLE), (stable.to_owned(), vec![test.to_owned()]));
        assert_eq!(notes(TEST), (test.to_owned(), vec![stable.to_owned()]));
    }
}
