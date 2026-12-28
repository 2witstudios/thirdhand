//! Windows' own window for opening files, and which files its button would open. It is known by the numbers that the
//! system gives its field and its button, never by what they are called.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, Prefix};
use std::time::Duration;

use engine::hands::{Action, Moment};
use engine::place::Place;
use engine::view::{FileWindow, Id, Role};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::UI::WindowsAndMessaging::{IDOK, WM_GETTEXT, WM_GETTEXTLENGTH};
use windows::core::HSTRING;

use crate::desk::{ask, class, id_in_parent, parent};
use crate::read::Node;
use crate::{classic, clock};

/// The field for the name in a window that opens files. One that saves them has another.
const NAME: usize = 1148;
/// Links to links beyond this are none that anybody made to be followed.
const LINKS: u8 = 8;

/// A page may ask for files this long after a click in it, and no longer.
const ASKS: Duration = Duration::from_secs(5);

/// Which page asked for the files of each window that is open.
#[derive(Default)]
pub(crate) struct Asked {
    /// The page of the control that was pressed last, if nothing was done since.
    pressed: Option<(Place, Moment)>,
    known: HashMap<isize, Option<Place>>,
}

impl Asked {
    /// Something is about to be done.
    pub(crate) fn after(&mut self, action: &Action) {
        let pressed = if let Action::Press(c) = action { Some(c).filter(|c| c.in_page()) } else { None };
        self.pressed = pressed.map(|c| (c.place.clone(), clock::now()));
    }

    /// A window that comes is for the page that was pressed just before. Which tab shows says nothing: a page can bring
    /// another one in front.
    fn by(&mut self, dialog: isize) -> Option<Place> {
        let pressed = &mut self.pressed;
        let new = || pressed.take().filter(|(_, at)| clock::now().since(*at) < ASKS).map(|(page, _)| page);
        self.known.entry(dialog).or_insert_with(new).clone()
    }
}

/// Those that are open.
pub(crate) fn windows(nodes: &HashMap<Id, Node>, asked: &mut Asked) -> Vec<FileWindow> {
    let until = clock::now() + engine::hands::LONGEST_CALL;
    // The box is in another one of the same number.
    let dialog = |mut window: isize, number: usize| {
        while window != 0 && id_in_parent(window) == number {
            window = parent(window)?;
        }
        Some(window).filter(|w| class(*w) == "#32770")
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
        Some((at, FileWindow { field: Some(field), open, files, page: None }))
    };
    let mut all: Vec<_> = of(Role::Combo, NAME).filter_map(opens).collect();
    asked.known.retain(|known, _| all.iter().any(|(at, _)| at == known));
    all.iter_mut().for_each(|(at, w)| w.page = asked.by(*at));
    all.into_iter().map(|(_, w)| w).collect()
}

/// What the field itself holds: the box around it can say something older.
fn text(edit: isize, until: Moment) -> Option<String> {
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
    if ["lnk", "url", "pif"].contains(&&*ending) || !near(path, LINKS) {
        return None;
    }
    let all = fs::canonicalize(path).ok().filter(|p| p.is_file())?;
    let all = all.to_str()?.strip_prefix(r"\\?\")?;
    all.as_bytes().get(1).is_some_and(|c| *c == b':').then(|| all.to_owned())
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
