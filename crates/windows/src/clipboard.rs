//! What sort of thing is on the clipboard, by the names of its formats. What is there is never read, and the clipboard isn't even
//! opened: while it is, no other app can use it.

use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

use engine::hands::{Clipboard, Holds};
use windows::Win32::System::DataExchange::{
    GetClipboardFormatNameW, GetClipboardSequenceNumber, GetUpdatedClipboardFormats,
};
use windows::Win32::System::Ole::CF_HDROP;

/// Parts of the names that files have there, and promised ones, as those of a mail or of another computer: the shell's
/// (`CFSTR_FILEDESCRIPTOR`, `CFSTR_FILECONTENTS`, `CFSTR_FILENAME`, `CFSTR_FILENAMEMAP`, `CFSTR_SHELLIDLIST`), and Firefox's.
const FILES: [&str; 5] = ["filegroupdescriptor", "filecontents", "filename", "shell idlist", "moz-file"];

pub(crate) fn now() -> Clipboard {
    // SAFETY: takes nothing.
    let count = || unsafe { GetClipboardSequenceNumber() };
    let before = count();
    let formats = formats().filter(|_| before != 0 && count() == before);
    // 0 says that it can't be told. Another number each time, so that nothing passes for unchanged.
    static UNTOLD: AtomicU64 = AtomicU64::new(1 << 32);
    let count = if before == 0 { UNTOLD.fetch_add(1, SeqCst) } else { before.into() };
    Clipboard { holds: holds(formats.as_deref()), count }
}

/// The number and the name of each format, of which Windows' own have none. Nothing if they can't be told.
fn formats() -> Option<Vec<(u32, String)>> {
    let (mut all, mut many) = ([0u32; 512], 0);
    // SAFETY: the buffer says its own size. It fails if there are more.
    unsafe { GetUpdatedClipboardFormats(&mut all, &mut many) }.ok()?;
    let name = |format: u32| {
        let mut name = [0u16; 256];
        // SAFETY: as above.
        let long = unsafe { GetClipboardFormatNameW(format, &mut name) };
        String::from_utf16_lossy(&name[..usize::try_from(long).unwrap_or(0)])
    };
    Some(all.get(..many as usize)?.iter().map(|f| (*f, name(*f))).collect())
}

fn holds(formats: Option<&[(u32, String)]>) -> Holds {
    // Names are given from 0xC000 on. One that isn't told could be anything.
    let named = |(number, name): &(u32, String)| *number < 0xC000 || !name.is_empty();
    let Some(formats) = formats.filter(|all| !all.is_empty()) else { return Holds::Unknown };
    let file = |(number, name): &(u32, String)| {
        let name = name.to_lowercase();
        *number == u32::from(CF_HDROP.0) || FILES.iter().any(|f| name.contains(f))
    };
    match () {
        () if formats.iter().any(file) => Holds::Files,
        () if formats.iter().all(named) => Holds::Plain,
        () => Holds::Unknown,
    }
}

#[cfg(test)]
#[path = "../tests/unit/clipboard.rs"]
mod tests;
