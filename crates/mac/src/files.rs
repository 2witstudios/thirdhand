//! The system's window for opening files: which files its button would open. It is known by the names that
//! macOS gives its parts, never by what they are called. An entry says which file it is by its number on the disk. It has no
//! field for a path from behind (HAND-4.2).

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use engine::hands::{Action, Answer, Moment};
use engine::view::{Asked, Control, FileWindow, Id, Role, View};
use objc2_core_foundation::CFBoolean;

use crate::act::No;
use crate::ax::{El, Lost, Names, Value};
use crate::session::Session;
use crate::{clock, ears, front, quirks};

mod disk;
mod whose;
use disk::{leads, path, whole};
use whose::theirs;

/// Chrome drops what is opened sooner after its window came (`select_file_dialog_bridge.mm`).
const YOUNG: Duration = Duration::from_millis(600);
/// How long an entry takes to be selected.
const SHOWS: Duration = Duration::from_millis(300);
const NO_ROWS: &str =
    "nothing can be selected in this view of the window for files. Ask the person to choose the file there";
const ICONS: &str = "The window shows its files as icons, and macOS doesn't tell which file an icon is. Ask the person to \
    choose the file there.";
const FOLDER: &str = "No file is chosen there, only a folder, and a whole folder can't be given from here. If the page wants \
    a folder, ask the person to give it in that window. Otherwise click the row of a file.";
/// How deep it is looked into.
const DEPTH: u8 = 14;
/// What a list says is selected in it: its rows, or whatever it has.
const SELECTED: [&str; 2] = ["AXSelectedRows", "AXSelectedChildren"];

/// One that is open.
struct Open {
    panel: El,
    since: Moment,
    told: FileWindow,
    /// Which file or folder each of its entries was.
    entries: Vec<(Id, PathBuf)>,
}

/// Those of one app, as they were read last.
pub(crate) struct Files {
    open: Vec<Open>,
    /// All there were right before the last step, also those of windows that weren't read.
    there: Vec<El>,
    pub(crate) asked: Asked<El>,
    app: i32,
    /// The number that the ears have for it, and the window that the last step was in, if it was in a page.
    key: usize,
    on: Option<El>,
}

impl Files {
    pub(crate) fn new(app: i32, key: usize) -> Files {
        let asked = Asked::new(quirks::FILES);
        Files { open: Vec::new(), there: Vec::new(), asked, app, key, on: None }
    }

    /// The windows for files among these controls.
    pub(crate) fn windows(
        &mut self,
        view: &mut View,
        el: impl Fn(Id) -> Option<El>,
        until: Moment,
    ) -> Vec<FileWindow> {
        let named = |c: &Control, name| el(c.id).filter(|el| is(el, name, until));
        let (mut now, mut panels) = (Vec::new(), Vec::new());
        for (i, c) in view.controls.iter().enumerate().filter(|(_, c)| c.role == Role::Dialog && !c.in_page())
        {
            let Some(panel) = named(c, "open-panel") else { continue };
            let mut inside = view.controls[i + 1..].iter().take_while(|o| o.depth > c.depth);
            let button = inside.find_map(|b| named(b, "OKButton").map(|_| b.id));
            let Some(open) = button.filter(|_| now.iter().all(|o: &Open| o.panel != panel)) else {
                continue;
            };
            let since = self.open.iter().find(|o| o.panel == panel).map_or_else(clock::now, |o| o.since);
            let files = chosen(&panel, until);
            let told = FileWindow::found(None, open, files);
            now.push(Open { panel, since, told, entries: Vec::new() });
            panels.push(i);
        }
        for (i, o) in panels.into_iter().zip(&mut now) {
            // What Safari says of its button can be from before the file was selected: a press asks once more.
            for c in view.controls[i..].iter_mut().filter(|c| c.disabled && c.id == o.told.open) {
                o.told.asleep = o.told.files.is_some();
                c.disabled = !o.told.asleep;
            }
            o.entries(&mut view.controls[i..], &el, until);
        }
        let seen: Vec<El> = now.iter().map(|o| o.panel.clone()).collect();
        let theirs = theirs(self.key, self.app, self.on.clone(), until);
        self.asked.seen(&seen, |w| there(w, until), theirs, clock::now());
        now.iter_mut().for_each(|o| o.told.page = self.asked.by(&o.panel));
        self.open = now;
        self.open.iter().map(|o| o.told.clone()).collect()
    }

    /// Whether this button opens files that are known. In Safari it stays disabled until the app has been in front, if they
    /// were selected from behind (run 52313914372).
    pub(crate) fn opens(&self, button: Id) -> bool {
        self.open.iter().any(|o| o.told.open == button && o.told.files.is_some())
    }

    /// Looks right before a step whether the same files are chosen still, and where links lead. `on` is what in a page it is for.
    pub(crate) fn still(&mut self, action: &Action, on: Option<El>, until: Moment) -> Result<(), No> {
        if matches!(action, Action::Fold(_)) {
            // A list of ours is closed whatever the window says.
            return Ok(());
        }
        let opens = |o: &&Open| match action {
            Action::Press(c) => c.id == o.told.open,
            _ => matches!(action, Action::Keys(..)),
        };
        let ready = self.open.iter().filter(opens).map(|o| o.since + YOUNG).max();
        if let Some(ready) = ready.filter(|at| *at > clock::now()) {
            if front::has(self.app) {
                // The person has the front back sooner than that.
                return Err(No::Cannot("its window has only just come. Do it once more"));
            }
            ears::wait(until.min(ready), || None::<()>);
        }
        self.same(until)?;
        if may_reach_one(action) {
            self.come(until)?;
        }
        self.on = on.and_then(|el| el.get("AXWindow", until).ok()?.element());
        self.asked.before(action, clock::now());
        Ok(())
    }

    /// Looks whether one came since the last read. A key would go to it unjudged, and it isn't from what is done next. That is said
    /// once of each: the person may have one open too, and what was looked at again since may go on.
    fn come(&mut self, until: Moment) -> Result<(), No> {
        let of = |el: &El, name| el.get(name, until).map(|all| all.elements());
        let windows = of(&El::app(self.app), "AXWindows");
        let named = |w: &El| w.get("AXIdentifier", until).map(|id| id.text() == "open-panel");
        let all = panels(windows, |w| of(w, "AXChildren"), named)?;
        let theirs = theirs(self.key, self.app, self.on.clone(), until);
        self.asked.seen(&all, |w| all.contains(w) || there(w, until), theirs, clock::now());
        let read = |w: &El| self.open.iter().any(|o| o.panel == *w);
        let new = news(&all, &self.there, read);
        self.there = all;
        if new { Err(No::Changed) } else { Ok(()) }
    }

    /// Whether the files are those that were judged. Asked once more right before keys go, which takes a moment.
    pub(crate) fn same(&self, until: Moment) -> Result<(), No> {
        let same = self.open.iter().all(|o| chosen(&o.panel, until) == o.told.files);
        if same { Ok(()) } else { Err(No::Changed) }
    }

    /// Selects an entry of such a window, and shows what is in a folder. Nothing is opened: where folders are chosen,
    /// that would give the page one. Nothing if this is a row of something else.
    pub(crate) fn select(&self, id: Id, el: &El, until: Moment) -> Result<Option<Answer>, No> {
        let was = self.open.iter().flat_map(|o| &o.entries).find(|(of, _)| *of == id);
        if was.is_some_and(|(_, was)| entry(el, until).ok().flatten().is_none_or(|(_, now)| now != *was)) {
            return Err(No::Changed);
        }
        let folder = self.open.iter().any(|o| o.told.folders.contains(&id));
        if el.get("AXRole", until)?.text() == "AXRow" {
            // In columns it shows by itself.
            if folder && el.takes("AXDisclosing", until)? {
                let _ = el.set("AXDisclosing", CFBoolean::new(true), until);
            }
            return Ok(None);
        }
        let (mut list, mut around) = (el.clone(), Vec::new());
        while around.len() < 6 && !list.takes("AXSelectedChildren", until)? {
            around.insert(0, list.clone());
            list = list.get("AXParent", until)?.element().ok_or(No::Cannot(NO_ROWS))?;
        }
        // Which of those around the name is the entry differs from view to view.
        let so = |it: &El| inside(&list, SELECTED[1], until).is_ok_and(|on| on == [it.clone()]).then_some(());
        let takes = |it: &El| {
            let _ = list.select(it, until);
            ears::wait(until.min(clock::now() + SHOWS), || so(it)).is_some()
        };
        Ok(Some(if around.iter().any(takes) { Answer::Shown } else { Answer::Silent }))
    }
}

impl Open {
    /// Tells what a press on each entry of this window does, and its name as a row where the view has none.
    fn entries(&mut self, controls: &mut [Control], el: &impl Fn(Id) -> Option<El>, until: Moment) {
        let depth = controls[0].depth;
        let mut row = None;
        let on = lists(&self.panel, until)
            .unwrap_or_default()
            .into_iter()
            .flat_map(|l| selected(&l, until).unwrap_or_default());
        let (on, chosen): (Vec<El>, Vec<PathBuf>) = on.filter_map(|one| entry(&one, until).ok()?).unzip();
        // Safari's button stays so from behind, whatever the page wants. The front is lent only for files that are known.
        let folder = self.told.files.is_none() && chosen.iter().any(|path| path.is_dir());
        let button = controls.iter().find(|c| folder && c.disabled && c.id == self.told.open);
        self.told.withheld.extend(button.map(|c| (c.id, FOLDER)));
        let mut pictures = Vec::new();
        for c in controls[1..].iter_mut().take_while(|c| c.depth > depth) {
            row = row.filter(|row| c.depth > *row);
            let Some(el) = el(c.id).filter(|_| row.is_none()) else { continue };
            as_row(c, &el, until);
            if c.role != Role::Row {
                pictures.extend((c.role == Role::Image).then_some((c.id, ICONS)));
                continue;
            }
            row = Some(c.depth);
            c.selected |= on.contains(&el);
            // One that can't say is neither, and is asked about as unclear.
            let Ok(entry) = entry(&el, until) else { continue };
            let path = entry.map(|e| e.1);
            let leads = path.as_deref().map(leads);
            self.entries.extend(path.map(|path| (c.id, path)));
            match leads {
                // A place of the sidebar has a name alone.
                None | Some(Some(true)) => self.told.folders.push(c.id),
                Some(Some(false)) => self.told.rows.push(c.id),
                Some(None) => {}
            }
        }
        // In "icon view" one stands for a file, and says only its name. In the others it is a preview.
        if self.entries.is_empty() {
            self.told.withheld.append(&mut pictures);
        }
    }
}

/// In columns and pictures an entry is the name of its file, in a field. It is told as the row it stands for.
pub(crate) fn as_row(c: &mut Control, el: &El, until: Moment) {
    if c.role == Role::Field && el.get("AXFilename", until).is_ok_and(|name| !name.text().is_empty()) {
        (c.role, c.label) = (Role::Row, std::mem::take(&mut c.value));
    }
}

/// Not if this is the name of a file in such a window. Text there renames the file, whether it is written or typed, and
/// the cursor alone opens the name for that. A click on a field is only ever the cursor put there.
pub(crate) fn no_name(s: &Session, el: &El, until: Moment) -> Result<(), No> {
    let named = match el.get("AXFilename", until) {
        Ok(name) => !name.text().is_empty(),
        Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost.into()),
        Err(lost) => lost == Lost::Unclear,
    };
    let within = |name| el.get(name, until).ok().and_then(|w| w.element());
    let panel = |w: El| ["open-panel", "save-panel"].iter().any(|name| is(&w, name, until));
    let own = || ["AXTopLevelUIElement", "AXWindow"].into_iter().filter_map(within).any(panel);
    if named && (own() || s.in_dialog(until)?) {
        return Err(No::Cannot(
            "it is the name of a file, which could be renamed. Click it, or the row that it is in",
        ));
    }
    Ok(())
}

/// One that is busy isn't read, and is there.
fn there(window: &El, until: Moment) -> bool {
    !matches!(window.get("AXRole", until), Err(Lost::Gone))
}

/// The windows for files among an app's windows and what is in them. An app that is busy may have one more than it says.
fn panels<W>(
    windows: Result<Vec<W>, Lost>,
    inside: impl Fn(&W) -> Result<Vec<W>, Lost>,
    named: impl Fn(&W) -> Result<bool, Lost>,
) -> Result<Vec<W>, No> {
    let mut all = match windows {
        Err(Lost::Nothing) => Vec::new(),
        Err(Lost::Gone | Lost::Unclear) => return Err(No::Changed),
        all => all?,
    };
    let known = |lost: &Lost| matches!(lost, Lost::Late | Lost::Refused);
    for at in 0..all.len() {
        all.extend(inside(&all[at]).or_else(|lost| if known(&lost) { Err(lost) } else { Ok(Vec::new()) })?);
    }
    let mut found = Vec::new();
    for w in all {
        if named(&w).or_else(|lost| if known(&lost) { Err(lost) } else { Ok(false) })? {
            found.push(w);
        }
    }
    Ok(found)
}

/// Whether this could go to a window for files that came meanwhile, or the page could have one from it.
fn may_reach_one(action: &Action) -> bool {
    matches!(action, Action::Keys(..)) || action.control().is_none_or(Control::in_page)
}

/// Whether there is one among them that wasn't there the last time and wasn't read either.
fn news<W: PartialEq>(all: &[W], there: &[W], read: impl Fn(&W) -> bool) -> bool {
    all.iter().any(|w| !there.contains(w) && !read(w))
}

fn is(el: &El, name: &str, until: Moment) -> bool {
    el.get("AXIdentifier", until).is_ok_and(|id| id.text() == name)
}

/// What it has of these. One that has none isn't one that can't say.
fn inside(el: &El, name: &'static str, until: Moment) -> Result<Vec<El>, Lost> {
    match el.get(name, until) {
        Err(Lost::Nothing) => Ok(Vec::new()),
        all => Ok(all?.elements()),
    }
}

/// The files that are selected, by their whole paths and with links followed. Nothing unless each is known, and nothing
/// else is selected but the folders on the way to them, of which a column has one.
fn chosen(panel: &El, until: Moment) -> Option<Vec<String>> {
    let (mut files, mut on_the_way) = (Vec::new(), Vec::new());
    for list in lists(panel, until)? {
        let paths = selected(&list, until).ok()?;
        let paths = paths.iter().map(|one| Ok(entry(one, until)?.map(|e| e.1)));
        let paths: Vec<Option<PathBuf>> = paths.collect::<Result<_, Lost>>().ok()?;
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

fn selected(list: &El, until: Moment) -> Result<Vec<El>, Lost> {
    let rows = inside(list, SELECTED[0], until)?;
    if rows.is_empty() { inside(list, SELECTED[1], until) } else { Ok(rows) }
}

/// Everything in the window that has something selected or could, the last column first.
fn lists(panel: &El, until: Moment) -> Option<Vec<El>> {
    let (mut found, mut left) = (Vec::new(), vec![(panel.clone(), 0)]);
    while let Some((el, depth)) = left.pop() {
        let role = el.get("AXRole", until).ok()?.text();
        if matches!(role.as_str(), "AXList" | "AXOutline" | "AXTable") {
            found.push(el);
        } else if depth < DEPTH && !matches!(role.as_str(), "AXButton" | "AXPopUpButton" | "AXStaticText") {
            left.extend(inside(&el, "AXChildren", until).ok()?.into_iter().map(|el| (el, depth + 1)));
        }
    }
    Some(found)
}

/// Which file or folder this row stands for. Nothing if it names two, or if a part of it couldn't say.
pub(crate) fn file(row: &El, until: Moment) -> Option<String> {
    static NAMES: LazyLock<Names> = LazyLock::new(|| Names::new(&["AXURL", "AXChildren"]));
    let about = |el: &El| {
        let all = el.ask(&NAMES, until).ok().filter(|all| !all.iter().any(Value::unclear))?;
        Some((path(&all[0].text()), all[1].elements()))
    };
    only(row.clone(), about)?.to_str().map(str::to_owned)
}

/// The one path that this and what is in it name.
fn only<E>(row: E, about: impl Fn(&E) -> Option<(Option<PathBuf>, Vec<E>)>) -> Option<PathBuf> {
    let (mut left, mut found) = (vec![row], None);
    while let Some(el) = left.pop() {
        let (path, inside) = about(&el)?;
        if path.is_some() && found.is_some() && path != found {
            return None;
        }
        found = path.or(found);
        left.extend(inside);
    }
    found
}

/// The entry in this row, cell or group, and which file or folder it is.
fn entry(el: &El, until: Moment) -> Result<Option<(El, PathBuf)>, Lost> {
    let mut left = vec![(el.clone(), 0)];
    while let Some((el, depth)) = left.pop() {
        match el.get("AXURL", until) {
            Err(Lost::Nothing) => {}
            url => {
                if let Some(path) = path(&url?.text()) {
                    return Ok(Some((el, path)));
                }
            }
        }
        if depth < 4 {
            left.extend(inside(&el, "AXChildren", until)?.into_iter().rev().map(|el| (el, depth + 1)));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[path = "../tests/unit/files.rs"]
mod tests;
