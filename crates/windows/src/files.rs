//! Windows' own window for opening files, and which files its button would open. It is known by the numbers that the
//! system gives its field and its button, never by what they are called.

use std::collections::HashMap;
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, Prefix};
use std::time::Duration;

use engine::hands::{Action, Attaches, Moment};
use engine::place::Place;
use engine::view::{Asked, FileWindow, Id, Role};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_ID_INFO, FileIdInfo, GetDriveTypeW, GetFileInformationByHandleEx,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOTOWNER, GetAncestor, IDOK, WM_GETTEXT, WM_GETTEXTLENGTH,
};
use windows::core::HSTRING;

use crate::desk::{ask, at, class, id_in_parent, parent};
use crate::read::Node;
use crate::{classic, clock, ears, used};

/// Such a window comes this long after its button was pressed at the latest, with some to spare.
pub(crate) const COMES: Duration = Duration::from_secs(10);

/// The field for the name in a window that opens files. One that saves them has another.
pub(crate) const NAME: usize = 1148;
pub(crate) const DIALOG: &str = "#32770";
/// Links to links beyond this are none that anybody made to be followed.
const LINKS: u8 = 8;

/// Those that are open.
pub(crate) fn windows(pid: u32, nodes: &HashMap<Id, Node>, asks: &mut Asks) -> Vec<FileWindow> {
    let until = clock::now() + engine::hands::LONGEST_CALL;
    // The box is in another one of the same number.
    let dialog = |mut window: isize, number: usize| {
        while window != 0 && id_in_parent(window) == number {
            window = parent(window)?;
        }
        Some(window).filter(|w| class(*w) == DIALOG)
    };
    let of = |role: Role, number: usize| {
        let mine =
            move |n: &Node| n.control.role == role && n.window != 0 && id_in_parent(n.window) == number;
        let all = nodes.iter().filter(move |(_, n)| mine(n));
        all.filter_map(move |(id, n)| Some((dialog(n.window, number)?, *id, n)))
    };
    let opens = |(at, field, node): (isize, Id, &Node)| {
        let (_, open, _) = of(Role::Button, IDOK.0 as usize).find(|(other, ..)| *other == at)?;
        let files = classic::field(node).and_then(|(edit, _)| named(&text(edit, until)?));
        Some((at, FileWindow::found(Some(field), open, files)))
    };
    let mut all: Vec<_> = of(Role::Combo, NAME).filter_map(opens).collect();
    let seen: Vec<isize> = all.iter().map(|(at, _)| *at).collect();
    // One that is busy isn't read, and is there.
    let there = |window: &isize| class(*window) == DIALOG;
    let lately = ears::tick().saturating_sub(COMES.as_millis() as u64);
    let (pressed, used) = (asks.pressed, |window| used::may_be_in(pid, window, lately));
    asks.pages.seen(&seen, there, |dialog| by_another(whose(*dialog), pressed, used), clock::now());
    all.iter_mut().for_each(|(at, w)| w.page = asks.pages.by(at));
    all.into_iter().map(|(_, w)| w).collect()
}

/// Which page asked for each of them, and where something was done last.
pub(crate) struct Asks {
    pages: Asked<isize>,
    /// The browser's window that it was in. Nothing if that can't be told.
    pressed: Option<isize>,
}

impl Asks {
    pub(crate) fn new() -> Asks {
        Asks { pages: Asked::new(COMES), pressed: None }
    }

    /// Something is about to be done.
    pub(crate) fn before(&mut self, action: &Action, nodes: &HashMap<Id, Node>) {
        let node = action.control().and_then(|c| nodes.get(&c.id));
        self.pressed = node.map(|n| outermost(n.host)).filter(|w| *w != 0);
        self.pages.before(action, clock::now());
    }

    /// That was done.
    pub(crate) fn after(&mut self, action: &Action) {
        self.pages.after(action);
    }

    /// This page was pressed for its window.
    pub(crate) fn awaits(&mut self, page: &Place) {
        self.pages.awaits(page);
    }
}

/// Whether another page than the one that was pressed can have brought a dialog of this window. A page asks in its own, so what the
/// person did in another one of the browser's doesn't count.
fn by_another(its: Option<isize>, pressed: Option<isize>, used: impl Fn(isize) -> bool) -> bool {
    its.is_none() || its != pressed || its.is_some_and(used)
}

/// The window that a dialog belongs to in the end, if it belongs to one.
fn whose(dialog: isize) -> Option<isize> {
    Some(outermost(dialog)).filter(|w| *w != 0 && *w != dialog)
}

/// The window that all of this belongs to, which can be itself.
fn outermost(window: isize) -> isize {
    // SAFETY: takes a handle; for one that is gone it gives none.
    unsafe { GetAncestor(at(window), GA_ROOTOWNER) }.0 as isize
}

/// What the field itself holds: the box around it can say something older.
pub(crate) fn text(edit: isize, until: Moment) -> Option<String> {
    let most = ask(edit, WM_GETTEXTLENGTH, 0, 0, until).filter(|n| *n < 32_768)? + 1;
    let mut held = vec![0u16; most];
    let got = ask(edit, WM_GETTEXT, most, held.as_mut_ptr() as isize, until).filter(|n| *n < most)?;
    Some(String::from_utf16_lossy(&held[..got]))
}

/// The files with these names: one, or several in quotes. Nothing unless each is known.
fn named(text: &str) -> Option<Vec<String>> {
    if !text.contains('"') {
        return Some(vec![whole(text)?]);
    }
    let parts: Vec<&str> = text.split('"').collect();
    let apart = parts.iter().step_by(2).all(|between| between.trim().is_empty());
    let files = parts.iter().skip(1).step_by(2).map(|name| whole(name)).collect();
    if apart && parts.len() % 2 == 1 { files } else { None }
}

/// The whole path of one file that is there, with links followed.
fn whole(name: &str) -> Option<String> {
    let path = Path::new(name);
    // To one without an ending the window adds one, and instead of a shortcut it opens what that is for.
    let ending = path.extension()?.to_string_lossy().to_lowercase();
    // Between two "%" the window may read the name of something else.
    if ["lnk", "url", "pif"].contains(&&*ending) || name.contains('%') || !near(path, LINKS) {
        return None;
    }
    let all = fs::canonicalize(path).ok().filter(|p| p.is_file())?;
    let all = all.to_str()?.strip_prefix(r"\\?\")?;
    all.as_bytes().get(1).is_some_and(|c| *c == b':').then(|| all.to_owned())
}

/// Which file one step can give a page, told as [`windows`] tells it, before anything is pressed.
pub(crate) fn attaches(path: &str) -> Attaches {
    let file = whole(path).and_then(|real| Some((number(&real)?, real)));
    file.map_or(Attaches::Untold, |(number, real)| Attaches::File(real, number))
}

/// What its disk calls a file: the volume, and the file there. Another one that is put in its place has another.
fn number(real: &str) -> Option<(u64, u128)> {
    // To be asked for nothing but this it needs no right, and keeps nobody from the file.
    let file = fs::OpenOptions::new().access_mode(0).open(real).ok()?;
    let mut all = FILE_ID_INFO::default();
    let (from, long) = (HANDLE(file.as_raw_handle()), size_of::<FILE_ID_INFO>() as u32);
    // SAFETY: the file is open for as long as this takes, and the place is passed with its size.
    unsafe { GetFileInformationByHandleEx(from, FileIdInfo, (&raw mut all).cast(), long) }.ok()?;
    Some((all.VolumeSerialNumber, one_of_its_own(all.FileId.Identifier)?))
}

/// Nothing if a disk says that it has no number for a file: that is all zeros, or all ones if it has no other than one that several
/// files share. Else each file there would be the same one.
fn one_of_its_own(number: [u8; 16]) -> Option<u128> {
    let number = u128::from_le_bytes(number);
    // One for a file of 64 bits can stand in the lower half alone.
    let none = [0, u128::MAX, u64::MAX.into()].contains(&number);
    (!none).then_some(number)
}

/// Whether a path and all links in it stay on this computer's drives. Another computer that is only asked for a file is
/// told who the person is.
fn near(path: &Path, links: u8) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(drive)) = parts.next() else { return false };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = drive.kind() else { return false };
    // SAFETY: an ordinary call. 2, 3, 5 and 6: a stick, a disk, a disc and memory. 4 is another computer's.
    let ours = unsafe { GetDriveTypeW(&HSTRING::from(format!("{}:\\", letter as char))) };
    // After the drive, a colon names something else inside a file.
    let plain = parts.next() == Some(Component::RootDir)
        && parts.all(|p| !p.as_os_str().to_string_lossy().contains(':'));
    // From the drive on: what is behind a link is asked for only once that is known to be near.
    let mut steps: Vec<&Path> = path.ancestors().collect();
    steps.reverse();
    let stays = |step: &Path| match fs::symlink_metadata(step) {
        Ok(is) if is.is_symlink() => links > 0 && fs::read_link(step).is_ok_and(|to| near(&to, links - 1)),
        is => is.is_ok(),
    };
    matches!(ours, 2 | 3 | 5 | 6) && plain && steps.into_iter().all(stays)
}

#[cfg(test)]
#[path = "../tests/unit/files.rs"]
mod tests;
