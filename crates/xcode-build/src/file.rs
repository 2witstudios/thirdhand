//! Opens the files a brief names, and no others, and says what they are.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

/// A file that was read.
#[derive(Clone, Debug)]
pub struct Found {
    /// Where it is.
    pub path: PathBuf,
    /// How long it is.
    pub size: u64,
    /// Made from its content, so it can be found again.
    pub mark: String,
    /// How it begins: enough to see what it is.
    pub begins: Vec<u8>,
}

/// Opens a file inside this folder, by no link on the way to it, and says what was opened: a name in a brief gives
/// nothing away that lies elsewhere, also when somebody puts a link there in the same moment.
pub fn inside(dir: &Path, name: &str) -> io::Result<Found> {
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
    use std::fs::{OpenOptions, symlink_metadata};
    use std::os::windows::fs::OpenOptionsExt as _;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let straight = || {
        let mut path = dir.to_owned();
        for part in parts {
            path.push(part);
            if symlink_metadata(&path).map_err(not_there)?.is_symlink() {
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
pub fn copied(mut file: &File, path: &Path, to: &mut dyn io::Write) -> io::Result<Found> {
    let mut hash = Hasher(Sha256::new(), Vec::new(), to);
    let size = io::copy(&mut file, &mut hash)?;
    let mark = hash.0.finalize().iter().take(10).fold(String::from("thirdhand-"), |mut s, b| {
        s += &format!("{b:02x}");
        s
    });
    Ok(Found { path: path.to_owned(), size, mark, begins: hash.1 })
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
