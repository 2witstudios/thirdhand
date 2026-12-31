//! Giving a website a file, through the system's own window for opening files. The person sees which file it is, by its
//! whole path and where a link leads, however its button is pressed: by a click, by Return, by a key that nobody can tell.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::Duration;

use serde_json::json;

use crate::asking::done;
use crate::deed::No;
use crate::found::Found;
use crate::hands::{Action, App, Kind, Moment};
use crate::list::distinct;
use crate::names::{Answers, answers};
use crate::own::hands_over;
use crate::place::Place;
use crate::question::{Question, Said};
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::risk::{Risk, quoted_to, told};
use crate::rules::{Answer, What};
use crate::set::in_list;
use crate::table::{Ruling, Table};
use crate::text::plainly;
use crate::told::names_pages;
use crate::view::{Control, Id, Role, View};
use crate::watch::Acted;

/// A window of the system's for opening files. The platform knows it by the system's own marks, never by what it says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileWindow {
    /// The field for the name of the file. If it has none, writing a path to the button has the window show that file: the
    /// answer is [`Told`](crate::hands::Answer::Told) once that one is chosen and no other, and else it is on its way.
    pub field: Option<Id>,
    /// The button that opens.
    pub open: Id,
    /// Whether that is disabled still, though files are chosen: it can have to see them in front first, and works from behind then.
    pub asleep: bool,
    /// The files that this button would open now, by their whole paths and with links followed. Nothing unless each of
    /// them is known to be there and to be the one.
    pub files: Option<Vec<String>>,
    /// The page that asked for them, which needn't be the one that shows now. Nothing if it can't be told.
    pub page: Option<Place>,
    /// Files that a press only selects, and shows nothing more by it. Nothing where a press can open one.
    pub rows: Vec<Id>,
    /// What only shows another folder in the same window when it is pressed: its places and plain folders, no package and
    /// no link. Nothing where a press can open one.
    pub folders: Vec<Id>,
}

/// What a platform says of a file that a page's button is to be pressed for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Attaches {
    /// Its windows aren't brought to a file in one step.
    No,
    /// They are, and it can't be told which file this is: none is there, it is on another computer, it opens another.
    Untold,
    /// Its whole path as the window tells it, with links followed, and the number that its disk has for it. Another file that is
    /// put in its place has another. It says nothing of what is in the file.
    File(String, (u64, u128)),
}

/// The window for files that this only looks around in, and whether it leaves the folder that shows. Only in one that a
/// page's own button brought up: in the person's own, another file could be selected just before they open theirs.
pub(crate) fn around<'v>(action: &Action, view: &'v View) -> Option<(&'v FileWindow, bool)> {
    let Action::Press(c) = action else { return None };
    let dialog = view.dialog(c.id).filter(|_| c.role == Role::Row && !c.in_page())?;
    let its = |w: &&FileWindow| w.page.is_some() && dialog.iter().any(|o| o.id == w.open);
    let window = view.file_windows.iter().find(its)?;
    let leaves = window.folders.contains(&c.id);
    (leaves || window.rows.contains(&c.id)).then_some((window, leaves))
}

impl FileWindow {
    /// One as it is found. Whose it is and what is in it comes after.
    pub fn found(field: Option<Id>, open: Id, files: Option<Vec<String>>) -> FileWindow {
        FileWindow { field, open, asleep: false, files, page: None, rows: Vec::new(), folders: Vec::new() }
    }

    /// Whether this is in it. The platform knows such a window, whatever its files and folders are called.
    pub(crate) fn holds(&self, c: &Control, view: &View) -> bool {
        !c.in_page() && view.dialog(self.open).is_some_and(|all| all.iter().any(|o| o.id == c.id))
    }

    /// Whether this says what a step there is about: the name of the file, or one that is chosen.
    pub(crate) fn chosen(&self, c: &Control, view: &View) -> bool {
        Some(c.id) == self.field || c.selected && in_list(c) && self.holds(c, view)
    }

    /// Whether this is what the page asks with: the field, and the buttons that open and refuse. All else in there is the
    /// person's, their files and folders, and none of the page's.
    pub(crate) fn asks_with(&self, c: &Control, view: &View) -> bool {
        // Beside the one that opens: a folder can be called "No".
        let beside = || view.get(self.open).is_some_and(|open| open.depth == c.depth);
        let refuses = || c.role == Role::Button && answers(&c.label) == Some(Answers::Refuses);
        Some(c.id) == self.field || c.id == self.open || beside() && refuses()
    }
}

/// What is said of it to one who may not know that such a window is open.
const NOT_NOW: &str = "It can't be used now, so nothing was done. Look again, and use what shows there.";

/// Why the platform doesn't have this used, if it is so. Escape closes such a window, whatever has the cursor.
pub(crate) fn withheld(app: &App, action: &Action, view: &View, table: &Table) -> Option<No> {
    if matches!(action, Action::Keys(chord, _) if chord.key == "escape" && !chord.commands()) {
        return None;
    }
    let c = action.control()?;
    let (_, why) = view.withheld.iter().find(|(id, _)| *id == c.id)?;
    Some(No::new(if names_pages(app, table) { why } else { NOT_NOW }, "always/withheld"))
}

/// Browsers let a page ask for files this long after something was done to it, and no longer. Its window can take a while to
/// come after that.
const ASKS: Duration = Duration::from_secs(5);

/// Which page asked for the files of each window that is open, by what the platform knows the window by. No system says
/// it, and the tab that shows needn't be the one: a page can bring another in front. Where two pages could have, or the
/// person was at it, it isn't known.
#[derive(Debug)]
pub struct Asked<W> {
    /// What was done this lately on another page can have brought a window. The page itself has [`ASKS`] less, never more:
    /// one that asked at its last moment would get another's.
    comes: Duration,
    /// The pages that are to bring one and haven't, however long ago that was.
    awaited: Vec<Place>,
    /// What something was done to lately: a page, or nothing if it can be any.
    lately: Vec<(Option<Place>, Moment)>,
    /// Whether the last of it was a press, which brought no window yet.
    pressed: bool,
    known: HashMap<W, Option<Place>>,
}

impl<W: Clone + Eq + Hash> Asked<W> {
    /// `comes` is how long after a press such a window comes on this platform at the latest, with some to spare.
    pub fn new(comes: Duration) -> Asked<W> {
        Asked { comes, awaited: Vec::new(), lately: Vec::new(), pressed: false, known: HashMap::new() }
    }

    /// This page was pressed for its window. Until one has come, none is another page's.
    pub fn awaits(&mut self, page: &Place) {
        self.awaited.push(page.clone());
    }

    /// Something is about to be done, and a window that comes isn't from what was done before.
    pub fn before(&mut self, action: &Action, now: Moment) {
        self.pressed = false;
        let on = action.control();
        // What is the browser's own lets no page ask.
        if !matches!(action, Action::Front | Action::Start(_)) && on.is_none_or(Control::in_page) {
            self.lately.push((on.map(|c| c.place.clone()), now));
        }
    }

    /// That was done. What wasn't done brings no window.
    pub fn after(&mut self, action: &Action) {
        self.pressed = matches!(action, Action::Press(c) if c.in_page());
    }

    /// These were seen. One that wasn't can still be there, and it stays what it was as long as it is. `theirs` is whether
    /// the person can have brought it.
    pub fn seen(&mut self, open: &[W], there: impl Fn(&W) -> bool, theirs: impl Fn(&W) -> bool, now: Moment) {
        self.known.retain(|window, _| there(window));
        self.lately.retain(|(_, at)| now.since(*at) < self.comes);
        let new: Vec<&W> = open.iter().filter(|w| !self.known.contains_key(*w)).collect();
        if new.is_empty() {
            return;
        }
        let last = self.lately.last().filter(|(_, at)| self.pressed && now.since(*at) < self.comes - ASKS);
        let page = last.and_then(|(page, _)| page.clone());
        let mut others = self.lately.iter().filter(|(other, _)| *other != page);
        let late = self.awaited.drain(..).any(|awaited| Some(awaited) != page);
        let one = others.next().is_none() && !late && new.len() == 1 && !theirs(new[0]);
        self.known.extend(new.into_iter().map(|w| (w.clone(), page.clone().filter(|_| one))));
        self.pressed = false;
    }

    /// The page that this one is for, if that can be told.
    pub fn by(&self, window: &W) -> Option<Place> {
        self.known.get(window).cloned().flatten()
    }
}

/// The most characters that name the files, and that name a folder. With the longest name of a website all of it then
/// fits where a question is shown, which cuts what doesn't. Files that can't be told there aren't known.
pub(crate) const MOST: usize = 480;
const FOLDER: usize = 200;

/// Whether a question can name all of these whole, and says what they are called.
pub(crate) fn fits(files: &[String]) -> bool {
    let long: usize = files.iter().map(|path| path.chars().count() + AND.len()).sum();
    !files.is_empty() && long <= MOST && files.iter().all(|path| told(path) && plainly(path) == *path)
}

/// Said of a step that can give one, if nobody can tell which.
pub(crate) const WHICH: &str = ", which can give a file (it can't be told which) to the website";

/// Between two of them.
const AND: &str = " and the file ";

/// What the person is asked once for each window, before the agent sees what is in another folder.
pub(crate) const LOOKS: &str = "look through your files to find one for the page";

/// What the person and the agent hear if a rule allows `upload`: nobody is to believe that it allows every file.
pub const FOR_FILES: &str = ". The `upload` rule covers no file: that takes one for a folder and website";

/// Another tab can have come in front since, and a page can bring one there.
const ASKED: &str = ", and it can't be told which website asked for it. The window is";

/// What a website would be given.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Given {
    /// The whole paths. Nothing if it can't be told which files.
    pub(crate) files: Option<Vec<String>>,
    /// The page that gets them, if it can be told.
    pub(crate) page: Option<Place>,
    /// What the button is called.
    pub(crate) button: String,
}

impl Given {
    /// Whether the person can be told which files they are, and which website gets them.
    pub(crate) fn is_known(&self) -> bool {
        self.files.is_some() && self.page.is_some()
    }

    /// The one folder that all of them are in themselves, with what a rule for it says.
    pub(crate) fn folder(&self) -> Option<(&str, String)> {
        let of = |path: &'_ str| path.rfind(if path.starts_with('/') { '/' } else { '\\' });
        let files = self.files.as_ref().filter(|_| self.page.is_some())?;
        let folder = files.first().and_then(|path| path.get(..=of(path)?))?;
        let same = folder.chars().count() <= FOLDER
            && files.iter().all(|path| path.get(..=of(path).unwrap_or(0)) == Some(folder));
        same.then(|| (folder, json!({ "folder": folder }).to_string()))
    }
}

/// Whether the person need not be asked for it: they see what it selects, or they let this agent look through that window.
pub(crate) fn may_look(table: &Table, action: &Action, view: &View, ruling: &Ruling) -> bool {
    ruling.answer == Answer::Ask
        && ruling.open.iter().all(|need| need.what == Some(What::Upload))
        && around(action, view).is_some_and(|(window, leaves)| {
            !leaves && !table.hides(window.open, view) || table.lets(window.open)
        })
}

/// They let it, for as long as that window is open. The next one is asked about again.
pub(crate) fn looked(table: &Table, action: &Action, view: &View) {
    if let Some((window, leaves)) = around(action, view)
        && (leaves || table.hides(window.open, view))
        && let Some((jobs, agent)) = table.typist()
    {
        jobs.typed(agent, window.open, "");
    }
}

/// Why it isn't done, and what works when they don't want an agent to look through their files.
pub(crate) fn no(question: &Question, said: Said) -> String {
    let works = if question.what.contains(LOOKS) {
        " Ask them to choose the file in that window themselves: it is still open."
    } else {
        ""
    };
    said.no() + works
}

/// What is to be said of looking around in this window. It is asked wherever giving a file is.
pub(crate) fn looks(window: &FileWindow) -> Found {
    let given = Given { files: Some(Vec::new()), page: window.page.clone(), button: String::new() };
    Found { given: Some(given), sale: true, ..Found::new(Risk::Look, LOOKS) }
}

/// Where a step is done: on the page that gets the files. If it can't be told which files, it can be about the person's own
/// as well, so then it is on these too.
pub(crate) fn on(found: Option<&Found>, places: Vec<Place>) -> Vec<Place> {
    let Some(given) = found.and_then(|f| f.given.as_ref()) else { return places };
    match (&given.page, &given.files) {
        (Some(page), Some(_)) => vec![page.clone()],
        (page, _) => distinct(page.iter().cloned().chain(places)),
    }
}

/// The system's window that a step is done in, if that can give a website files and it is known to be done there.
pub(crate) fn window<'v>(
    app: &App,
    action: &Action,
    view: &'v View,
    found: &Found,
) -> Option<&'v FileWindow> {
    // A key can go wherever the cursor is, so that has to be known, and in there.
    let at = match (action, cursor(view)) {
        (Action::Keys(..), Cursor::In(c)) => Some(c),
        (Action::Keys(..), _) => return None,
        _ => None,
    };
    let things = reach(app, action, view);
    let on: Vec<_> = things.iter().flat_map(Thing::controls).chain(action.control()).chain(&at).collect();
    let known = found.given.is_some() && !on.is_empty();
    view.file_windows.iter().find(|w| known && on.iter().all(|c| w.holds(c, view)))
}

/// Says of a step that it gives a website files, if it can.
pub(crate) fn note(app: &App, action: &Action, view: &View, things: &[Thing], found: &mut Found) {
    let Some(given) = given(app, action, view, things, found) else { return };
    let marked = found.risks.contains(&Risk::Marked);
    match &given.files {
        // The window behind it is a page's, which can say anything of it.
        Some(files) => {
            let all: Vec<String> = files.iter().map(|path| quoted_to(path, MOST)).collect();
            let asked = if given.page.is_some() { "" } else { ASKED };
            found.title = format!("give the website the file {}{asked}", all.join(AND));
            found.risks = [Risk::Upload].into_iter().chain(marked.then_some(Risk::Marked)).collect();
            found.says.clear();
            // A sum in a path is none.
            found.sale = true;
        }
        None => {
            // Which keys is said at the end.
            let keys = matches!(action, Action::Keys(..));
            let title = if keys { found.title.clone() } else { done(action, &found.title) };
            found.title = title + WHICH;
            found.risks.retain(|risk| *risk != Risk::Upload);
            found.risks.insert(0, Risk::Upload);
            if !found.risks.contains(&Risk::Unclear) {
                found.risks.push(Risk::Unclear);
            }
        }
    }
    found.habit = None;
    found.given = Some(given);
}

fn given(app: &App, action: &Action, view: &View, things: &[Thing], found: &Found) -> Option<Given> {
    // Escape only ever closes such a window.
    if app.kind != Kind::Browser || matches!(action, Action::Keys(chord, _) if chord.key == "escape") {
        return None;
    }
    // What nobody can tell goes to the window in use, and that is this one: the page behind it is off.
    let blind = |thing: &Thing| {
        matches!(
            thing,
            Thing::Dark(_)
                | Thing::Hidden(_)
                | Thing::Sent(None, _)
                | Thing::Written(Cursor::Unseen | Cursor::Nowhere)
        )
    };
    let open = || view.controls.iter().any(|c| hands_over(app, c, view));
    if !(found.risks.contains(&Risk::Upload) || things.iter().any(blind) && open()) {
        return None;
    }
    // Its button and nothing else, or Return in its field.
    let does = |w: &FileWindow, thing: &Thing| match thing {
        Thing::Used(c) => c.id == w.open,
        Thing::Sent(Some(c), by) => Some(c.id) == w.field && by.iter().all(|b| b.id == w.open),
        _ => false,
    };
    let window = view.file_windows.iter().find(|w| !things.is_empty() && things.iter().all(|t| does(w, t)));
    let button = window.and_then(|w| view.get(w.open)).map_or(String::new(), |c| c.label.clone());
    // Whatever it is that opens them: with one such window it is for the page of that.
    let page = window.or(view.file_windows.first().filter(|_| view.file_windows.len() == 1));
    let page = page.and_then(|w| w.page.clone());
    Some(Given { files: window.and_then(|w| w.files.clone()).filter(|files| fits(files)), page, button })
}

/// Notes what this agent put into a window's field for files: of that field it is told its own words alone.
pub(crate) fn typed(table: &Table, acted: &Acted) {
    if let Action::Write(c, text) = &acted.action
        && acted.before.file_windows.iter().any(|w| w.field == Some(c.id))
        && let Some((jobs, agent)) = table.typist()
    {
        jobs.typed(agent, c.id, text);
    }
}

/// What stands for the rest.
pub(crate) const MORE: &str = "more than you may see";

/// What the agent hears of a question, all of it or only that there was one, and that a rule for every file covers none.
pub(crate) fn heard(what: &str, whole: bool) -> String {
    let files = if what.contains(FOR_FILES) { FOR_FILES } else { "" };
    if whole { what.to_owned() } else { format!("{MORE}{files}") }
}

#[cfg(test)]
#[path = "../tests/unit/handing.rs"]
mod tests;
