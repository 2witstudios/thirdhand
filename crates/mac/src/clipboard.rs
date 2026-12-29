//! What sort of thing is on the clipboard, by the names of its kinds. What is there is never read: macOS can tell the
//! person of that, and it is theirs.

use engine::hands::{Clipboard, Holds};
use objc2_app_kit::NSPasteboard;

/// Parts of the names that files and promised files have there, in small letters: of today, of AppKit's older ones, and of
/// Carbon's, "furl" and "hfs " in hexadecimal numbers.
const FILES: [&str; 5] = ["file-url", "promise", "filenames", "6675726c", "68667320"];

pub(crate) fn now() -> Clipboard {
    let board = NSPasteboard::generalPasteboard();
    let count = || board.changeCount().unsigned_abs() as u64;
    let before = count();
    // Of everything that is there, and not only of the first thing.
    let kinds = board.types().map(|all| all.to_vec().iter().map(|kind| kind.to_string()).collect::<Vec<_>>());
    Clipboard { holds: holds(kinds.as_deref().filter(|_| count() == before)), count: before }
}

/// Nothing if macOS doesn't say, or if it changed meanwhile.
fn holds(kinds: Option<&[String]>) -> Holds {
    // Nor is it sure that nothing is there if none is named: macOS can keep it from us.
    let Some(kinds) = kinds.filter(|all| !all.is_empty()) else { return Holds::Unknown };
    let any = |parts: &[&str]| kinds.iter().any(|k| parts.iter().any(|p| k.to_lowercase().contains(p)));
    match () {
        () if any(&FILES) => Holds::Files,
        // Text that can have files in it, and only its contents say whether it does.
        () if any(&["rtfd"]) => Holds::Unknown,
        () => Holds::Plain,
    }
}

#[cfg(test)]
#[path = "../tests/unit/clipboard.rs"]
mod tests;
