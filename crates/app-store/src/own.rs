//! Files of the tool's own. What is sent comes from a copy that was fingerprinted while it was made: whoever can write
//! the file it came from could swap it after the person was asked.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek as _, SeekFrom};
use std::path::{Component, Path};
use std::process;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use sha2::{Digest, Sha256};

use crate::check::Media;
use crate::kept;
use crate::picture;
use crate::trouble::Trouble;
use crate::wire::Body;

/// Copies of the files to send, one behind the other in one file: a brief can name more than a program may open.
pub(crate) struct Own<'a> {
    /// The tool's own, for the file. It is made with the first copy.
    folder: Option<&'a Path>,
    file: Option<Arc<File>>,
    /// Where each begins, by its mark.
    at: BTreeMap<String, u64>,
}

impl<'a> Own<'a> {
    pub(crate) fn new(folder: Option<&'a Path>) -> Own<'a> {
        Own { folder, file: None, at: BTreeMap::new() }
    }

    /// Fails when the file isn't any more what `media` says.
    pub(crate) fn take(&mut self, media: &Media) -> Result<(), Trouble> {
        let failed = |e: io::Error| Trouble::Failed(format!("{}: {e}", media.path.display()));
        let all = if let Some(all) = &self.file {
            all
        } else {
            let new = nameless(self.folder).map_err(|e| {
                Trouble::Failed(format!("no safe place for what is sent, so nothing was: {e}"))
            })?;
            self.file.insert(Arc::new(new))
        };
        let begins = (&**all).seek(SeekFrom::End(0)).map_err(failed)?;
        // Whatever it opens has to be the same, byte for byte.
        let from = File::open(&media.path).map_err(failed)?;
        if copied(&from, &media.path, &mut &**all).map_err(failed)?.mark != media.mark {
            return Err(Trouble::OutOfBounds(format!(
                "{} was changed after it was looked at. It wasn't sent",
                media.path.display()
            )));
        }
        self.at.insert(media.mark.clone(), begins);
        Ok(())
    }

    /// Part of one of them.
    pub(crate) fn part(&self, media: &Media, offset: u64, length: u64) -> Result<Body, Trouble> {
        let inside = offset.checked_add(length).is_some_and(|end| end <= media.size);
        let begins = self.at.get(&media.mark).filter(|_| inside);
        let (Some(begins), Some(file)) = (begins, &self.file) else {
            return Err(Trouble::OutOfBounds(
                "Apple asked for something else than the file that was looked at".to_owned(),
            ));
        };
        Ok(Body::Part { file: Arc::clone(file), offset: begins + offset, length })
    }
}

/// A new file that nobody else can open: it has no name on a Mac or on Linux, and is locked on Windows. It is gone
/// with us. It is made in the tool's own folder, where nobody else can have put something in its place.
pub(crate) fn nameless(folder: Option<&Path>) -> io::Result<File> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder = kept::ours(folder)?;
    let path = folder.join(format!("app-store-{}-{n}.part", process::id()));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        const DELETE_ON_CLOSE: u32 = 0x0400_0000;
        options.share_mode(0).custom_flags(DELETE_ON_CLOSE);
    }
    let file = options.open(&path)?;
    #[cfg(unix)]
    {
        fs::remove_file(&path)?;
        kept::same_owner(folder, &file)?;
    }
    Ok(file)
}

/// Opens a file inside this folder, by no link on the way to it, and says what was opened: a name in a brief gives
/// nothing away that lies elsewhere, also when somebody puts a link there in the same moment.
pub(crate) fn inside(dir: &Path, name: &str) -> io::Result<Media> {
    let parts: Option<Vec<&OsStr>> = Path::new(name)
        .components()
        .map(|part| if let Component::Normal(part) = part { Some(part) } else { None })
        .collect();
    let file = opened(dir, &parts.filter(|p| !p.is_empty()).ok_or_else(elsewhere)?)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("no file"));
    }
    copied(&file, &dir.join(name), &mut io::sink())
}

fn elsewhere() -> io::Error {
    io::Error::other("a link, or outside the brief's folder. Put the file itself there")
}

/// Each folder is opened in the one before, so that nothing can be exchanged in between.
#[cfg(unix)]
fn opened(dir: &Path, parts: &[&OsStr]) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, openat};
    use rustix::io::Errno;
    let gone = |e: io::Error| if e.kind() == io::ErrorKind::NotFound { missing() } else { e };
    let mut at = File::open(dir).map_err(gone)?;
    for (n, part) in parts.iter().enumerate() {
        // Without waiting, should it be a pipe.
        let kind = if n + 1 < parts.len() { OFlags::DIRECTORY } else { OFlags::NONBLOCK };
        let how = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | kind;
        at = File::from(openat(&at, *part, how, Mode::empty()).map_err(|e| match e {
            Errno::LOOP | Errno::NOTDIR => elsewhere(),
            Errno::NOENT => missing(),
            e => e.into(),
        })?);
    }
    Ok(at)
}

/// Windows opens a link itself with this. The folders on the way are looked at before and after.
#[cfg(windows)]
fn opened(dir: &Path, parts: &[&OsStr]) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let straight = || {
        let mut path = dir.to_owned();
        for part in parts {
            path.push(part);
            if fs::symlink_metadata(&path).map_err(not_there)?.is_symlink() {
                return Err(elsewhere());
            }
        }
        Ok(path)
    };
    let path = straight()?;
    if path.is_dir() {
        return Err(io::Error::other("no file"));
    }
    let file =
        OpenOptions::new().read(true).custom_flags(OPEN_REPARSE_POINT).open(&path).map_err(not_there)?;
    if straight().is_err() || file.metadata()?.is_symlink() {
        return Err(elsewhere());
    }
    Ok(file)
}

#[cfg(windows)]
fn not_there(e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::NotFound { missing() } else { e }
}

/// In the same words on every system.
fn missing() -> io::Error {
    io::Error::other("there is no such file")
}

/// Reads a file once, and copies what it reads. `path` is where it lies.
pub(crate) fn copied(mut file: &File, path: &Path, to: &mut dyn io::Write) -> io::Result<Media> {
    let mut hash = Hasher(Sha256::new(), Vec::new(), to);
    let size = io::copy(&mut file, &mut hash)?;
    let mark = hash.0.finalize().iter().take(10).fold(String::from("thirdhand-"), |mut s, b| {
        s += &format!("{b:02x}");
        s
    });
    let begins = hash.1.get(4..8).unwrap_or_default();
    let film = [b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"].iter().any(|k| *k == begins);
    Ok(Media { path: path.to_owned(), size, mark, picture: picture::read(&hash.1), film })
}

/// Hashes a file of any length, copies it and keeps its beginning.
struct Hasher<'a>(Sha256, Vec<u8>, &'a mut dyn io::Write);

impl io::Write for Hasher<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.2.write_all(bytes)?;
        self.0.update(bytes);
        // Longer than whatever cameras and editors put before the picture.
        if self.1.len() < 1 << 24 {
            self.1.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
