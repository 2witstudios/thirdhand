//! What a command is about to replace at Apple, so that it can be put back: a new file for each run, in a folder that
//! only this tool uses. Nothing of it lies beside the brief, where an agent works.

use std::env;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Error, ErrorKind, Read as _, Result, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::apple::Apple;
use crate::brief::Brief;
use crate::moment;
use crate::plan::Change;
use crate::trouble::Trouble;

/// Where they are kept for this person. None when the system doesn't say where their folder is.
pub fn folder() -> Option<PathBuf> {
    let of = |name: &str| env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let own = if cfg!(windows) {
        of("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        of("HOME")?.join("Library/Application Support")
    } else {
        of("HOME")?.join(".local/state")
    };
    Some(own.join("app-store").join("kept"))
}

/// Keeps what Apple has for each of these, and gives the file. Comes before the first write: what can't be kept isn't
/// replaced.
pub(crate) fn keep(
    folder: Option<&Path>,
    brief: &Brief,
    replaced: &[&Change],
    apple: &Apple<'_>,
    now: u64,
) -> std::result::Result<PathBuf, Trouble> {
    let app = format!("{} {}", brief.app.bundle_id, brief.app.platform);
    let line = |c: &&Change| {
        // A secret has one use, and a file isn't it.
        let was = if c.is_secret() { json!("not kept") } else { apple.hidden(&c.have) };
        let line = json!({ "at": moment::said(now), "app": app, "version": brief.release.version,
            "replaced": c.what, "was": was });
        format!("{line}\n")
    };
    let text: String = replaced.iter().map(line).collect();
    let name = format!("{}-{}", brief.app.bundle_id, moment::said(now).replace(':', "-"));
    let done = ours(folder).and_then(|folder| write(folder, &name, &text));
    done.map_err(|e| {
        let place = folder.map(|f| format!("{}: ", f.display())).unwrap_or_default();
        Trouble::Failed(format!(
            "what is at Apple now couldn't be kept, so nothing was replaced or sent: {place}{e}"
        ))
    })
}

/// Makes the folder, or makes sure that it is one, the person's alone, and no link to elsewhere.
pub(crate) fn ours(folder: Option<&Path>) -> Result<&Path> {
    let folder = folder.ok_or_else(|| Error::other("this account has no home folder"))?;
    let mut new = DirBuilder::new();
    new.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    // The tool's own folder, and the one in it.
    for place in [folder.parent().unwrap_or(folder), folder] {
        match new.create(place) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        let about = fs::symlink_metadata(place)?;
        if !about.is_dir() {
            return Err(Error::other("something else than a folder is in its place"));
        }
        #[cfg(unix)]
        if std::os::unix::fs::MetadataExt::mode(&about) & 0o077 != 0 {
            return Err(Error::other("others can open this folder"));
        }
    }
    Ok(folder)
}

/// Whether the folder is of whoever made this file in it.
#[cfg(unix)]
pub(crate) fn same_owner(folder: &Path, file: &File) -> Result<()> {
    use std::os::unix::fs::MetadataExt as _;
    if file.metadata()?.uid() == fs::symlink_metadata(folder)?.uid() {
        return Ok(());
    }
    Err(Error::other("this folder is someone else's"))
}

fn write(folder: &Path, name: &str, text: &str) -> Result<PathBuf> {
    let mut options = OpenOptions::new();
    // Takes no file and no link that is there already.
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let open = |n: u32| {
        let path = folder.join(format!("{name}-{n}.jsonl"));
        options.open(&path).map(|file| (file, path))
    };
    let mut first =
        (1..1000).map(open).find(|o| !matches!(o, Err(e) if e.kind() == ErrorKind::AlreadyExists));
    let (mut file, path): (File, PathBuf) =
        first.take().unwrap_or_else(|| Err(Error::other("too many files of this second")))?;
    #[cfg(unix)]
    same_owner(folder, &file)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    let mut there = String::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_string(&mut there)?;
    if there == text { Ok(path) } else { Err(Error::other("it doesn't hold what was written")) }
}
