//! Giving a website a file, through the system's own window for opening files. The person sees which file it is, by its
//! whole path and where a link leads, however its button is pressed: by a click, by Return, by a key that nobody can tell.

use serde_json::json;

use crate::found::Found;
use crate::hands::{Action, App, Kind};
use crate::own::hands_over;
use crate::reach::{Cursor, Thing};
use crate::risk::{Risk, quoted_to, told};
use crate::text::plainly;
use crate::view::{Id, View};

/// A window of the system's for opening files. The platform knows it by the system's own marks, never by what it says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileWindow {
    /// The field for the name of the file, if it has one.
    pub field: Option<Id>,
    /// The button that opens.
    pub open: Id,
    /// The files that this button would open now, by their whole paths and with links followed. Nothing unless each of
    /// them is known to be there and to be the one.
    pub files: Option<Vec<String>>,
}

/// The most characters that name the files, and that name a folder. With the longest name of a website all of it then
/// fits where a question is shown, which cuts what doesn't. Files that can't be told there aren't known.
const MOST: usize = 480;
const FOLDER: usize = 200;

/// Between two of them.
const AND: &str = " and the file ";

/// What a website would be given.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Given {
    /// The whole paths. Nothing if it can't be told which files.
    pub(crate) files: Option<Vec<String>>,
    /// What the button is called.
    pub(crate) button: String,
}

impl Given {
    /// The one folder that all of them are in themselves, with what a rule for it says.
    pub(crate) fn folder(&self) -> Option<(&str, String)> {
        let of = |path: &'_ str| path.rfind(if path.starts_with('/') { '/' } else { '\\' });
        let files = self.files.as_ref()?;
        let folder = files.first().and_then(|path| path.get(..=of(path)?))?;
        let same = folder.chars().count() <= FOLDER
            && files.iter().all(|path| path.get(..=of(path).unwrap_or(0)) == Some(folder));
        same.then(|| (folder, json!({ "folder": folder }).to_string()))
    }
}

/// Says of a step that it gives a website files, if it can.
pub(crate) fn note(app: &App, action: &Action, view: &View, things: &[Thing], found: &mut Found) {
    let Some(given) = given(app, action, view, things, found) else { return };
    let marked = found.risks.contains(&Risk::Marked);
    match &given.files {
        // The window behind it is a page's, which can say anything of it.
        Some(files) => {
            let all: Vec<String> = files.iter().map(|path| quoted_to(path, MOST)).collect();
            found.title = format!("give the website the file {}", all.join(AND));
            found.risks = [Risk::Upload].into_iter().chain(marked.then_some(Risk::Marked)).collect();
            found.says.clear();
            // A sum in a path is none.
            found.sale = true;
        }
        None => {
            found.title =
                format!("{}, which can give the website a file, and it can't be told which", found.title);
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
            Thing::Dark(_) | Thing::Hidden(_) | Thing::Sent(None, _) | Thing::Written(Cursor::Unseen)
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
    let shown = |files: &Vec<String>| {
        let long: usize = files.iter().map(|path| path.chars().count() + AND.len()).sum();
        !files.is_empty() && long <= MOST && files.iter().all(|path| told(path) && plainly(path) == *path)
    };
    let button = window.and_then(|w| view.get(w.open)).map_or(String::new(), |c| c.label.clone());
    Some(Given { files: window.and_then(|w| w.files.clone()).filter(shown), button })
}
