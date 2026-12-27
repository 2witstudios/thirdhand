//! Files of the tool's own. What is sent comes from a copy that was fingerprinted while it was made: whoever can write
//! the file it came from could swap it after the person was asked.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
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
        if copied(&media.path, &mut &**all).map_err(failed)?.mark != media.mark {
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

/// A file inside this folder, and no link on the way to it: a name in a brief gives nothing away that lies elsewhere.
pub(crate) fn inside(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let mut path = dir.to_owned();
    for part in Path::new(name).components() {
        path.push(part);
        let plain = matches!(part, std::path::Component::Normal(_));
        if !plain || fs::symlink_metadata(&path).map_err(missing)?.is_symlink() {
            return Err(io::Error::other("a link, or outside the brief's folder. Put the file itself there"));
        }
    }
    if path.is_file() { Ok(path) } else { Err(io::Error::other("no file")) }
}

/// In the same words on every system.
fn missing(e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::NotFound { io::Error::other("there is no such file") } else { e }
}

pub(crate) fn open(path: &Path) -> io::Result<Media> {
    copied(path, &mut io::sink())
}

/// Reads a file once, and copies what it reads.
pub(crate) fn copied(path: &Path, to: &mut dyn io::Write) -> io::Result<Media> {
    let (mut hash, mut file) = (Hasher(Sha256::new(), Vec::new(), to), File::open(path)?);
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
