//! The system's window for opening files: which files its button would open. It is known by the names that
//! macOS gives its parts, never by what they are called. An entry says which file it is by its number on the disk. It has no
//! field for a path from behind (HAND-4.2).

use std::path::{Path, PathBuf};
use std::time::Duration;

use engine::hands::{Action, Moment};
use engine::view::{Asked, Control, FileWindow, Id, Role, View};
use objc2::rc::Retained;
use objc2_foundation::{
    NSNumber, NSString, NSURL, NSURLIsAliasFileKey, NSURLResourceKey, NSURLVolumeIsLocalKey,
};

use crate::act::No;
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears};

/// Chrome drops what is opened sooner after its window came (`select_file_dialog_bridge.mm`).
const YOUNG: Duration = Duration::from_millis(600);
/// How deep it is looked into.
const DEPTH: u8 = 14;
/// What a list says is selected in it: its rows, or whatever it has.
const SELECTED: [&str; 2] = ["AXSelectedRows", "AXSelectedChildren"];

/// One that is open.
struct Open {
    panel: El,
    since: Moment,
    told: FileWindow,
}

/// Those of one app, as they were read last.
#[derive(Default)]
pub(crate) struct Files {
    open: Vec<Open>,
    pub(crate) asked: Asked<El>,
}

impl Files {
    /// The windows for files among these controls.
    pub(crate) fn windows(
        &mut self,
        view: &View,
        el: impl Fn(Id) -> Option<El>,
        until: Moment,
    ) -> Vec<FileWindow> {
        let named = |c: &Control, name| el(c.id).filter(|el| is(el, name, until));
        let mut now = Vec::new();
        for (i, c) in view.controls.iter().enumerate().filter(|(_, c)| c.role == Role::Dialog && !c.in_page())
        {
            let Some(panel) = named(c, "open-panel") else { continue };
            let mut inside = view.controls[i + 1..].iter().take_while(|o| o.depth > c.depth);
            let button = inside.find_map(|b| named(b, "OKButton").map(|_| b.id));
            let Some(open) = button.filter(|_| now.iter().all(|o: &Open| o.panel != panel)) else {
                continue;
            };
            let since = self.open.iter().find(|o| o.panel == panel).map_or_else(clock::now, |o| o.since);
            let told = FileWindow {
                field: None,
                open,
                files: chosen(&panel, until),
                page: None,
                rows: Vec::new(),
                folders: Vec::new(),
            };
            now.push(Open { panel, since, told });
        }
        self.asked.open(|window| now.iter().any(|o| o.panel == *window));
        now.iter_mut().for_each(|o| o.told.page = self.asked.by(&o.panel, clock::now()));
        self.open = now;
        self.open.iter().map(|o| o.told.clone()).collect()
    }

    /// Looks right before a step whether the same files are chosen still, and where links lead.
    pub(crate) fn still(&mut self, action: &Action, until: Moment) -> Result<(), No> {
        if matches!(action, Action::Press(_) | Action::Keys(..)) {
            for o in &self.open {
                ears::wait(until.min(o.since + YOUNG), || None::<()>);
            }
        }
        self.same(until)?;
        self.asked.before();
        Ok(())
    }

    /// Whether the files are those that were judged. Asked once more right before keys go, which takes a moment.
    pub(crate) fn same(&self, until: Moment) -> Result<(), No> {
        let same = self.open.iter().all(|o| chosen(&o.panel, until) == o.told.files);
        if same { Ok(()) } else { Err(No::Changed) }
    }
}

/// Not if this is the name of a file in such a window. Text there renames the file, whether it is written or typed, and
/// a click or the cursor alone opens the name for that.
pub(crate) fn no_name(s: &Session, el: &El, until: Moment) -> Result<(), No> {
    let named = match el.get("AXFilename", until) {
        Ok(name) => !name.text().is_empty(),
        Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost.into()),
        Err(_) => false,
    };
    if named && s.in_dialog(until)? {
        return Err(No::Cannot(
            "it is the name of a file, which could be renamed. Click the row that it is in",
        ));
    }
    Ok(())
}

fn is(el: &El, name: &str, until: Moment) -> bool {
    el.get("AXIdentifier", until).is_ok_and(|id| id.text() == name)
}

fn inside(el: &El, name: &'static str, until: Moment) -> Vec<El> {
    el.get(name, until).map(|all| all.elements()).unwrap_or_default()
}

/// The files that are selected, by their whole paths and with links followed. Nothing unless each is known, and nothing
/// else is selected but the folders on the way to them, of which a column has one.
fn chosen(panel: &El, until: Moment) -> Option<Vec<String>> {
    let (mut files, mut on_the_way) = (Vec::new(), Vec::new());
    for list in lists(panel, until)? {
        let selected = SELECTED.map(|name| inside(&list, name, until));
        let selected = selected.into_iter().find(|all| !all.is_empty()).unwrap_or_default();
        let paths: Vec<Option<PathBuf>> = selected.iter().map(|one| entry(one, until).map(|e| e.1)).collect();
        // The sidebar's have a name alone.
        if paths.iter().all(Option::is_none) {
            continue;
        }
        let paths: Vec<PathBuf> = paths.into_iter().collect::<Option<_>>()?;
        match &paths[..] {
            [folder] if folder.is_dir() => on_the_way.push(folder.canonicalize().ok()?),
            _ if !files.is_empty() => return None,
            _ => files = paths.iter().map(|path| whole(path)).collect::<Option<Vec<String>>>()?,
        }
    }
    let leads = on_the_way.iter().all(|folder| files.iter().all(|file| Path::new(file).starts_with(folder)));
    (leads && !files.is_empty() && clock::now() < until).then_some(files)
}

/// Everything in the window that has something selected or could, the last column first.
fn lists(panel: &El, until: Moment) -> Option<Vec<El>> {
    let (mut found, mut left) = (Vec::new(), vec![(panel.clone(), 0)]);
    while let Some((el, depth)) = left.pop() {
        let role = el.get("AXRole", until).ok()?.text();
        if matches!(role.as_str(), "AXList" | "AXOutline" | "AXTable") {
            found.push(el);
        } else if depth < DEPTH && !matches!(role.as_str(), "AXButton" | "AXPopUpButton" | "AXStaticText") {
            left.extend(inside(&el, "AXChildren", until).into_iter().map(|el| (el, depth + 1)));
        }
    }
    Some(found)
}

/// The entry in this row, cell or group, and which file or folder it is.
fn entry(el: &El, until: Moment) -> Option<(El, PathBuf)> {
    let mut left = vec![(el.clone(), 0)];
    while let Some((el, depth)) = left.pop() {
        if let Some(path) = el.get("AXURL", until).ok().and_then(|url| path(&url.text())) {
            return Some((el, path));
        }
        if depth < 4 {
            left.extend(inside(&el, "AXChildren", until).into_iter().rev().map(|el| (el, depth + 1)));
        }
    }
    None
}

/// The path that an address on this disk has now, also one by the file's number.
fn path(address: &str) -> Option<PathBuf> {
    let url = NSURL::URLWithString(&NSString::from_str(address)).filter(|url| url.isFileURL())?;
    Some(PathBuf::from(url.filePathURL()?.path()?.to_string()))
}

/// The whole path of a file that is there, with links followed. Not of an alias, which the window opens something else for,
/// nor of a file on another computer.
fn whole(path: &Path) -> Option<String> {
    let path = path.is_absolute().then(|| path.canonicalize().ok())?.filter(|path| path.is_file())?;
    // SAFETY: constants that AppKit's own libraries hold.
    let (alias, local) = unsafe { (NSURLIsAliasFileKey, NSURLVolumeIsLocalKey) };
    let yes = |key| about(&path, key)?.downcast::<NSNumber>().ok().map(|n| n.boolValue());
    (yes(alias) == Some(false) && yes(local) == Some(true)).then(|| path.to_str().map(str::to_owned))?
}

fn about(path: &Path, key: &NSURLResourceKey) -> Option<Retained<objc2::runtime::AnyObject>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
    let mut value = None;
    // SAFETY: `value` is ours to write to, and what the key names is looked at before it is used.
    unsafe { url.getResourceValue_forKey_error(&mut value, key) }.ok()?;
    value
}

#[cfg(test)]
#[path = "../tests/unit/files.rs"]
mod tests;
