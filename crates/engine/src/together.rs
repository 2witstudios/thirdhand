//! One question for a page's button and for the file that it is pressed for: which buttons may share one, and what that yes
//! counts for. It counts for one press of the button that opens, for that very file and that page.

use std::cell::Cell;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use crate::deeds::begins;
use crate::found::Found;
use crate::guard::Case;
use crate::handing::{Given, MOST, WHICH, fits};
use crate::hands::{Action, App};
use crate::later::settles;
use crate::letters::{readable, spaced};
use crate::names::{answers, confirms, risks};
use crate::place::{Place, Site};
use crate::risk::{Risk, quoted_to};
use crate::rules::{Answer, What};
use crate::table::{Button, Deed, Ruling, Table, sites};
use crate::view::{Control, FileWindow, Id};

/// What a disk calls a file, whatever its name is: another one that is put in its place has another.
type Number = (u64, u64);

/// A file that a page's button is about to be pressed for.
pub(crate) struct With {
    /// The page's button, and once its window has come the one in there that opens.
    button: Id,
    opens: bool,
    page: Place,
    /// Giving the page that file, as far as rules go.
    deed: Deed,
    /// Its whole path with links followed, and its number. Nothing if either can't be told.
    file: Option<(String, Number)>,
    /// Whether the leave that was given last is by the person's yes to both.
    yes: Cell<bool>,
}

impl With {
    pub(crate) fn new(table: &Table, app: &App, of: &Control, path: &str) -> With {
        let sites = sites(app, &of.place);
        let known = !sites.is_empty() && !sites.contains(&Site::Untold);
        let file = looked_up(path).filter(|_| known);
        let files = file.iter().map(|(real, _)| real.clone()).collect();
        let given = Given { files: Some(files), page: Some(of.place.clone()), button: String::new() };
        let exactly = given.folder().map(|(_, folder)| folder);
        // What the button in the window is called shows only later, so a rule for the folder counts whatever it calls it.
        let names = exactly.iter().flat_map(|folder| table.called(folder)).collect();
        let button = Button { names, exactly, ..Button::default() };
        let whats = vec![What::Upload];
        let deed = Deed { app: app.key.clone(), sites, whats, gives: true, button, ..Deed::default() };
        With { button: of.id, opens: false, page: of.place.clone(), deed, file, yes: Cell::default() }
    }

    /// What the table says of giving the page the file, if this is the press of the page's button for it. From here on a
    /// yes counts that is still to come.
    pub(crate) fn ruling(&self, table: &Table, action: &Action) -> Option<Ruling> {
        if self.opens || !matches!(action, Action::Press(c) if c.id == self.button) {
            return None;
        }
        self.yes.set(false);
        Some(table.rule(&self.deed))
    }

    /// Whether one question may be about both: the button would be asked about by itself, as one that may send, upload or do
    /// what nobody knows, and nothing it is called or stands under says more than that.
    pub(crate) fn joins(&self, case: &Case<'_>, found: &Found, button: &Ruling, file: &Ruling) -> bool {
        let Action::Press(c) = &case.action else { return false };
        let kinds = [Risk::Send, Risk::Upload, Risk::Unclear];
        let plain = |name: &String| {
            let more = begins(&spaced(&readable(name))) || settles(name) || confirms(name);
            !more && answers(name).is_none() && risks(name).iter().all(|risk| *risk == Risk::Upload)
        };
        self.file.is_some()
            && [&c.label, &c.value].into_iter().all(plain)
            && found.risks.iter().all(|risk| kinds.contains(risk))
            && found.open.is_empty()
            && found.says.is_empty()
            && button.open.iter().all(|need| kinds.iter().any(|kind| need.what == Some(kind.what())))
            && gives_only(file)
    }

    /// Says of the button that it gives this file, and no more that it can't be told which.
    pub(crate) fn names(&self, found: &mut Found) {
        let Some((real, _)) = &self.file else { return };
        found.title = found.title.strip_suffix(WHICH).unwrap_or(&found.title).to_owned();
        found.given = None;
        found.with = format!(", and give the website the file {}", quoted_to(real, MOST));
    }

    /// The person said yes to both.
    pub(crate) fn agreed(&self) {
        self.yes.set(true);
    }

    /// The same for the window that came of that press, if they did.
    pub(crate) fn opened(self, open: Id) -> Option<With> {
        self.yes.get().then_some(With { button: open, opens: true, ..self })
    }

    /// Whether their yes was to this press as well: of the button that opens, for that file and that page, and for nothing
    /// that came to it since.
    pub(crate) fn covers(&self, action: &Action, found: &Found, ruling: &Ruling) -> bool {
        let given = found.given.as_ref();
        let its = |c: &Control| self.opens && self.yes.get() && c.id == self.button;
        matches!(action, Action::Press(c) if its(c))
            && found.risks == [Risk::Upload]
            && found.open.is_empty()
            && given.is_some_and(|g| self.is(g.files.as_ref(), g.page.as_ref()))
            && gives_only(ruling)
    }

    /// Whether a window would open that file, and for that page.
    pub(crate) fn shows(&self, window: &FileWindow) -> bool {
        self.is(window.files.as_ref(), window.page.as_ref())
    }

    fn is(&self, files: Option<&Vec<String>>, page: Option<&Place>) -> bool {
        let real = self.file.as_ref().map(|(real, _)| real);
        files.is_some_and(|all| all.iter().eq(real)) && page == Some(&self.page)
    }

    /// Whether the file is the one that they were asked about, and not another that was put in its place.
    pub(crate) fn is_there(&self) -> bool {
        self.file.as_ref().is_some_and(|file| looked_up(&file.0).as_ref() == Some(file))
    }
}

fn gives_only(ruling: &Ruling) -> bool {
    ruling.answer == Answer::Ask && ruling.open.iter().all(|need| need.what == Some(What::Upload))
}

/// How long a disk has to answer. One on the network can hang for minutes.
const SOON: Duration = Duration::from_millis(500);
/// So many of them may hang at once. Then no file can be told until one answers.
const HANGING: usize = 16;
static LOOKING: AtomicUsize = AtomicUsize::new(0);

/// Where a path leads with links followed, and the number of what is there. Nothing unless it is a file that a question can
/// name whole.
fn looked_up(path: &str) -> Option<(String, Number)> {
    soon(path, on_disk)
}

/// Where a path leads with links followed.
pub(crate) fn leads(path: &str) -> Option<PathBuf> {
    soon(path, |path| Path::new(path).canonicalize().ok())
}

/// What the disk says of a path, if it says so soon.
fn soon<T: Send + 'static>(path: &str, ask: fn(&str) -> Option<T>) -> Option<T> {
    if LOOKING.fetch_add(1, Ordering::SeqCst) >= HANGING {
        LOOKING.fetch_sub(1, Ordering::SeqCst);
        return None;
    }
    let (path, (tell, told)) = (path.to_owned(), channel());
    let look = move || {
        let file = ask(&path);
        LOOKING.fetch_sub(1, Ordering::SeqCst);
        let _ = tell.send(file);
    };
    if thread::Builder::new().spawn(look).is_err() {
        LOOKING.fetch_sub(1, Ordering::SeqCst);
    }
    told.recv_timeout(SOON).ok()?
}

fn on_disk(path: &str) -> Option<(String, Number)> {
    let real = Path::new(path).canonicalize().ok()?;
    let file = real.metadata().ok().filter(Metadata::is_file)?;
    let real = real.to_str()?.to_owned();
    fits(std::slice::from_ref(&real)).then_some((real, number(&file)?))
}

#[cfg(unix)]
fn number(file: &Metadata) -> Option<Number> {
    use std::os::unix::fs::MetadataExt;
    Some((file.dev(), file.ino()))
}

/// Not told here yet, so each is asked about by itself.
#[cfg(not(unix))]
fn number(_: &Metadata) -> Option<Number> {
    None
}
