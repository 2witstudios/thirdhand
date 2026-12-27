//! A copy of a file, for sending exactly the bytes that were looked at: whoever can write the file could swap it
//! between the last look and the sending.

use std::fs::{self, DirBuilder};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, process};

use crate::check::{Media, open};
use crate::trouble::Trouble;

/// Gone again when it was sent.
pub(crate) struct Own {
    pub(crate) media: Media,
    folder: PathBuf,
}

impl Own {
    /// Fails when the file isn't any more what `media` says.
    pub(crate) fn of(media: &Media) -> Result<Own, Trouble> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let failed = |e: std::io::Error| Trouble::Failed(format!("{}: {e}", media.path.display()));
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("app-store-own-{}-{n}", process::id()));
        let mut new = DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        // Fails when it is there already, so nobody can have put a folder of theirs in its place.
        new.create(&folder).map_err(failed)?;
        let mut own = Own { media: media.clone(), folder };
        own.media.path = own.folder.join("file");
        // On a Mac this takes no time and no room.
        fs::copy(&media.path, &own.media.path).map_err(failed)?;
        if open(&own.media.path).map_err(failed)?.mark != media.mark {
            return Err(Trouble::OutOfBounds(format!(
                "{} was changed after it was looked at. It wasn't sent",
                media.path.display()
            )));
        }
        Ok(own)
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// A file inside this folder, and no link on the way to it: a name in a brief gives nothing away that lies elsewhere.
pub(crate) fn inside(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let mut path = dir.to_owned();
    for part in Path::new(name).components() {
        path.push(part);
        let plain = matches!(part, std::path::Component::Normal(_));
        if !plain || fs::symlink_metadata(&path)?.is_symlink() {
            return Err(std::io::Error::other(
                "a link, or outside the brief's folder. Put the file itself there",
            ));
        }
    }
    if path.is_file() { Ok(path) } else { Err(std::io::Error::other("no file")) }
}
