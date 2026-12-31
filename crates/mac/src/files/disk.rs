//! What a file or a folder on this computer is, by its path or its number on the disk.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use engine::hands::Attaches;
use objc2::rc::Retained;
use objc2_foundation::{
    NSNumber, NSString, NSURL, NSURLIsAliasFileKey, NSURLIsPackageKey, NSURLLocalizedNameKey,
    NSURLResourceKey, NSURLVolumeIsLocalKey,
};

/// Which file one step can give a page, told as its window tells it, before anything is pressed.
pub(crate) fn attaches(path: &str) -> Option<Attaches> {
    let real = whole(Path::new(path))?;
    let about = std::fs::metadata(&real).ok()?;
    Some((real, (about.dev(), u128::from(about.ino()))))
}

/// What the person sees a folder called.
pub(super) fn called(path: &Path) -> Option<String> {
    // SAFETY: a constant that AppKit's own libraries hold.
    let name = about(path, unsafe { NSURLLocalizedNameKey })?;
    name.downcast::<NSString>().ok().map(|name| name.to_string())
}

/// Whether this shows another folder when it is selected. Nothing for a package, for a link to a folder, and for what
/// can't be told.
pub(super) fn leads(path: &Path) -> Option<bool> {
    if path.is_dir() {
        // SAFETY: a constant that AppKit's own libraries hold.
        let package = yes(path, unsafe { NSURLIsPackageKey });
        return (package == Some(false) && !path.is_symlink()).then_some(true);
    }
    whole(path).map(|_| false)
}

/// The path that an address on this disk has now, also one by the file's number.
pub(super) fn path(address: &str) -> Option<PathBuf> {
    // macOS writes a line to its log for each other address that is asked for its path (run 52368293440).
    let url = NSURL::URLWithString(&NSString::from_str(address)).filter(|url| url.isFileURL())?;
    Some(PathBuf::from(url.filePathURL()?.path()?.to_string()))
}

/// The whole path of a file that is there, with links followed. Not of an alias, which the window opens something else for,
/// nor of a file on another computer.
pub(super) fn whole(path: &Path) -> Option<String> {
    let path = path.is_absolute().then(|| path.canonicalize().ok())?.filter(|path| path.is_file())?;
    // SAFETY: constants that AppKit's own libraries hold.
    let (alias, local) = unsafe { (NSURLIsAliasFileKey, NSURLVolumeIsLocalKey) };
    (yes(&path, alias) == Some(false) && yes(&path, local) == Some(true))
        .then(|| path.to_str().map(str::to_owned))?
}

fn yes(path: &Path, key: &NSURLResourceKey) -> Option<bool> {
    about(path, key)?.downcast::<NSNumber>().ok().map(|n| n.boolValue())
}

fn about(path: &Path, key: &NSURLResourceKey) -> Option<Retained<objc2::runtime::AnyObject>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
    let mut value = None;
    // SAFETY: `value` is ours to write to, and what the key names is looked at before it is used.
    unsafe { url.getResourceValue_forKey_error(&mut value, key) }.ok()?;
    value
}
