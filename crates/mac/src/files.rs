//! The system's window for opening files: which files its button would open, and having it show one by its path. It is
//! known by the names that macOS gives its parts, never by what they are called.
//!
//! It has no field for a path from behind. An entry says which file it is by its number on the disk, and only what is
//! selected afterwards says what became of selecting: the list answers with an error when it worked (HAND-4.2).

use std::path::{Path, PathBuf};
use std::time::Duration;

use engine::hands::{Action, Answer, Moment};
use engine::view::{Asked, Control, FileWindow, Id, Role, View};
use objc2::rc::Retained;
use objc2_core_foundation::CFBoolean;
use objc2_foundation::{
    NSNumber, NSString, NSURL, NSURLIsAliasFileKey, NSURLLocalizedNameKey, NSURLResourceKey,
    NSURLVolumeIsLocalKey,
};

use crate::act::No;
use crate::ax::{El, Lost};
use crate::{clock, ears};

/// Chrome drops what is opened sooner after its window came (`select_file_dialog_bridge.mm`).
const YOUNG: Duration = Duration::from_millis(600);
/// How long a folder that was selected has to show what is in it.
const SHOWS: Duration = Duration::from_millis(700);
/// How deep it is looked into.
const DEPTH: u8 = 14;
/// What a list says is selected in it: its rows, or whatever it has.
const SELECTED: [&str; 2] = ["AXSelectedRows", "AXSelectedChildren"];

/// One that is open.
struct Open {
    panel: El,
    button: El,
    since: Moment,
    told: FileWindow,
    /// The places that were selected on the way to a file, and when.
    tried: Vec<(PathBuf, Moment)>,
}

/// Those of one app, as they were read last.
#[derive(Default)]
pub(crate) struct Files {
    open: Vec<Open>,
    asked: Asked<El>,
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
            let button = inside.find_map(|b| Some((b.id, named(b, "OKButton")?)));
            let Some((open, button)) = button.filter(|_| now.iter().all(|o: &Open| o.panel != panel)) else {
                continue;
            };
            let old = self.open.iter_mut().find(|o| o.panel == panel);
            let (since, tried) =
                old.map_or((clock::now(), Vec::new()), |o| (o.since, std::mem::take(&mut o.tried)));
            let told = FileWindow { field: None, open, files: chosen(&panel, until), page: None };
            now.push(Open { panel, button, since, told, tried });
        }
        self.asked.open(|window| now.iter().any(|o| o.panel == *window));
        now.iter_mut().for_each(|o| o.told.page = self.asked.by(&o.panel, clock::now()));
        self.open = now;
        self.open.iter().map(|o| o.told.clone()).collect()
    }

    /// Looks right before a step whether the same files are chosen still, and where links lead.
    pub(crate) fn still(&mut self, action: &Action, until: Moment) -> Result<(), No> {
        for o in &self.open {
            if matches!(action, Action::Press(_) | Action::Keys(..)) {
                ears::wait(until.min(o.since + YOUNG), || None::<()>);
            }
        }
        if !matches!(action, Action::Write(..)) {
            self.same(until)?;
        }
        self.asked.after(action, clock::now());
        Ok(())
    }

    /// Whether the files are those that were judged. Asked once more right before keys go, which takes a moment.
    pub(crate) fn same(&self, until: Moment) -> Result<(), No> {
        let same = self.open.iter().all(|o| chosen(&o.panel, until) == o.told.files);
        if same { Ok(()) } else { Err(No::Changed) }
    }

    /// One go at having the window with this button show that file and no other. Nothing if it is no such button.
    pub(crate) fn show(&mut self, c: &Control, path: &str, until: Moment) -> Option<Result<Answer, No>> {
        self.open.iter_mut().find(|o| o.told.open == c.id).map(|o| o.show(path, until))
    }
}

impl Open {
    fn show(&mut self, path: &str, until: Moment) -> Result<Answer, No> {
        let file = whole(Path::new(path)).ok_or(No::Cannot("there is no such file that can be told"))?;
        let there = |until| chosen(&self.panel, until) == Some(vec![file.clone()]);
        let near = nearest(&self.panel, Path::new(&file), until);
        if let Some((at, el)) = &near
            && at == Path::new(&file)
        {
            if !there(until) {
                select(el, until)?;
            }
            let on = || self.button.get("AXEnabled", until).is_ok_and(|on| on.flag() == Some(true));
            let done = ears::wait(until.min(clock::now() + SHOWS), || (on() && there(until)).then_some(()));
            return Ok(if done.is_some() { Answer::Told } else { Answer::Shown });
        }
        let tried = |at: &Path| self.tried.iter().filter(|(was, _)| was == at).count();
        let long = |at: &Path| at.as_os_str().len();
        let shown = near.as_ref().map_or(0, |(at, _)| long(at));
        let waits = self.tried.last().is_some_and(|(was, at)| {
            shown <= long(was) && clock::now().since(*at) < if shown == 0 { SHOWS * 3 } else { SHOWS }
        });
        let next = match near {
            _ if waits => return Ok(Answer::Shown),
            // Selecting it shows what is in it in columns alone. Elsewhere it is opened, or unfolded in its list.
            Some((at, el)) if tried(&at) == 0 => {
                select(&el, until)?;
                at
            }
            Some((at, el)) if tried(&at) < 3 => {
                unfold(&el, until)?;
                at
            }
            // The nearest place of the sidebar that wasn't tried.
            _ => {
                let mut places = Path::new(&file).ancestors().skip(1).filter(|at| tried(at) == 0);
                let place = places.find_map(|at| Some((at, place(&self.panel, &called(at)?, until)?)));
                let Some((at, row)) = place else {
                    // Its sidebar can come after it.
                    if clock::now().since(self.since) < SHOWS * 3 {
                        return Ok(Answer::Shown);
                    }
                    return Err(No::Cannot(
                        "the window for files shows no way to it: nothing in its sidebar leads there, or the folder is hidden. Put the file into a folder that its sidebar shows",
                    ));
                };
                let _ = row.set("AXSelected", CFBoolean::new(true), until);
                at.to_owned()
            }
        };
        self.tried.push((next, clock::now()));
        Ok(Answer::Shown)
    }
}

/// Whether this is the name of a file in such a window. Many of them take text, and the file would be renamed.
pub(crate) fn names_one(el: &El, until: Moment) -> Result<bool, No> {
    match el.get("AXFilename", until) {
        Ok(name) => Ok(!name.text().is_empty()),
        Err(lost @ (Lost::Late | Lost::Refused)) => Err(lost.into()),
        Err(_) => Ok(false),
    }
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

/// What the window shows that is the furthest on the way to this file.
fn nearest(panel: &El, file: &Path, until: Moment) -> Option<(PathBuf, El)> {
    // The last column is the furthest. Rows of the sidebar are no files.
    for list in lists(panel, until)? {
        let mut best: Option<(PathBuf, El)> = None;
        // Those of a view of pictures are in sections.
        let rows = inside(&list, "AXRows", until);
        let sections = if rows.is_empty() { inside(&list, "AXChildren", until) } else { rows };
        let of = |el: &El| {
            if el.get("AXRole", until).is_ok_and(|r| r.text() == "AXList") {
                inside(el, "AXChildren", until)
            } else {
                vec![el.clone()]
            }
        };
        for one in sections.iter().flat_map(of) {
            let Some((el, path)) = entry(&one, until) else { break };
            let further = best.as_ref().is_none_or(|(at, _)| path.as_os_str().len() > at.as_os_str().len());
            if further && file.starts_with(&path) {
                best = Some((path, el));
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

/// Selects this and nothing else: the row it is in, or else it or what is around it in its list.
fn select(entry: &El, until: Moment) -> Result<(), No> {
    let (mut one, mut around) = (entry.clone(), Vec::new());
    for _ in 0..6 {
        if one.takes("AXSelected", until)? {
            return one.set("AXSelected", CFBoolean::new(true), until).or(Ok(()));
        }
        if one.get("AXRole", until)?.text() != "AXList" {
            around.insert(0, one.clone());
        }
        let Some(up) = one.get("AXParent", until)?.element() else { break };
        one = up;
        if one.takes("AXSelectedChildren", until)? {
            for it in &around {
                let _ = one.select(it, until);
                let so = || (inside(&one, "AXSelectedChildren", until) == [it.clone()]).then_some(());
                if ears::wait(until.min(clock::now() + SHOWS / 3), so).is_some() {
                    return Ok(());
                }
            }
            return Ok(());
        }
    }
    Err(No::Cannot("nothing can be selected in this view of the window for files"))
}

/// Shows what is in a folder, where that takes more than selecting it.
fn unfold(entry: &El, until: Moment) -> Result<(), No> {
    let mut at = entry.clone();
    for _ in 0..4 {
        if at.takes("AXDisclosing", until)? {
            return at.set("AXDisclosing", CFBoolean::new(true), until).or(Ok(()));
        }
        let Some(up) = at.get("AXParent", until)?.element() else { break };
        at = up;
    }
    entry.perform("AXOpen", until).or(Ok(()))
}

/// The row of the sidebar with this name.
fn place(panel: &El, name: &str, until: Moment) -> Option<El> {
    let rows = lists(panel, until)?.into_iter().flat_map(|list| inside(&list, "AXRows", until));
    let says = |row: &El| {
        let cells = inside(row, "AXChildren", until);
        let mut parts = cells.iter().flat_map(|cell| inside(cell, "AXChildren", until));
        parts.any(|part| {
            let text = part.get("AXRole", until).is_ok_and(|role| role.text() == "AXStaticText");
            text && part.get("AXValue", until).is_ok_and(|value| value.text() == name)
        })
    };
    rows.into_iter().find(says)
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

/// What the person sees a folder called.
fn called(path: &Path) -> Option<String> {
    // SAFETY: as above.
    let name = about(path, unsafe { NSURLLocalizedNameKey })?;
    name.downcast::<NSString>().ok().map(|name| name.to_string())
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
