//! A file for a website in one step: its button is pressed, the file is put into the system's window for files, and that
//! is told to open it. The person is asked as for any step that gives a file.

use std::path::Path;
use std::time::Duration;

use serde_json::json;

use crate::chord::Stays;
use crate::guard::Verdict;
use crate::hands::{Action, Answer, Kind, Scope};
use crate::place::Place;
use crate::receipt::{Reason, Receipt, failed};
use crate::run::{MOVED, Run};
use crate::together::With;
use crate::view::{Control, FileWindow, Id, Role};

const OTHER: &str =
    "A window for files is open already. Choose the file with its button that opens, or cancel it.";
const NOT_NOW: &str = "It can't be used now, so nothing was done. Try again later.";
const NONE: &str = "It was pressed, and no window for files came up. It can still come: look \
    again before you press anything else, and if it isn't there then, press the button again.";
const UNTOLD: &str = "A window for files came, and it can't be told which website asked for it, so nothing was chosen in it. Cancel \
     it, and do this once more in 20 seconds.";
/// Of a window that the agent may not hear of. That none came would have it press again, and learn by the difference.
const CAME: &str =
    "It was pressed, and what came of it can't be told. Don't press it again: ask the person to look.";
const LATE: &str = "It was pressed, and the app doesn't answer since. Its window for files can still come: look again before you press anything else.";
const ROWS: &str =
    "The window for files is open and takes no path on this system, so the file is chosen by its rows.";
const FIRST: &str =
    " Click the first folder of the path that is there, or ask the person to choose the file. Then";
const OPENS: &str = "That could give the website a file that the person wasn't asked about, so it wasn't done. Click the \
    button that opens, or use `choose`.";
const NOT_IT: &str =
    "The window for files doesn't show that file, so nothing was opened, and the window is still open.";
const ANOTHER: &str = "The window for files doesn't show that file, so nothing was opened.";
const NOT_FOUND: &str = "The window for files couldn't be brought to that file, so nothing was opened. Do it once more, or ask \
    the person to choose the file.";
const SWAPPED: &str = "The file has changed since the person was asked, so it wasn't opened. Do it once more, and they are asked \
    about it as it is now.";
const PRESSED: &str = "The page's button was pressed, and this gave the website no file.";
/// How long a window without a field may take to come to a file, folder by folder.
const DOWN: Duration = Duration::from_secs(20);

impl Run<'_> {
    /// Whether this is a file for the button of a page, or for the one that opens in a window for files.
    pub(crate) fn gives(&self, of: &Control, path: &str) -> bool {
        let whole = path.starts_with('/') || path.get(1..3) == Some(":\\");
        let button = !of.role.unfolds() && !of.role.writes() && (of.in_page() || self.opens(of.id).is_some());
        whole && button && self.watch.app.kind == Kind::Browser
    }

    /// Whether the agent may hear of this window for files: it may be on the page that asked, and the guard would let it use
    /// this control, or ask.
    pub(crate) fn hears(&self, window: &FileWindow, c: &Control) -> bool {
        let page = window.page.clone().unwrap_or_else(|| Place::page("", None));
        self.guard.enters(self.table, &self.watch.app, &page).is_ok()
            && !matches!(self.judge(Action::Press(c.clone()), None), Verdict::Never(_))
    }

    /// The window for files whose button this is.
    pub(crate) fn opens(&self, open: Id) -> Option<&FileWindow> {
        self.seen.file_windows.iter().find(|w| w.open == open)
    }

    /// Nothing that could open a file in a window that takes no path: nobody could be told which one, and for which website. Only
    /// what is known to open none goes there, and to another window.
    pub(crate) fn opens_none(&mut self, action: Action) -> Result<Action, Receipt> {
        let Some(window) = self.seen.file_windows.iter().find(|w| w.field.is_none()) else {
            return Ok(action);
        };
        let cursor = self.seen.focus.and_then(|id| self.seen.get(id));
        let page = cursor.is_some_and(Control::in_page);
        let lists = |c: &Control| c.role == Role::Row || c.role.writes() || !c.role.acts();
        let goes = match &action {
            Action::Keys(chord, _) if !page => match chord.stays() {
                Some(Stays::Moves) => true,
                Some(_) => cursor.is_none_or(lists),
                None => false,
            },
            Action::Menu(_) => page,
            Action::Open(c) => {
                !self.seen.dialog(c.id).is_some_and(|all| all.iter().any(|o| o.id == window.open))
            }
            _ => true,
        };
        if goes {
            return Ok(action);
        }
        // Whether they may use the button, and not whether this key.
        let window = window.clone();
        self.table.chord = None;
        let hears = self.seen.get(window.open).is_some_and(|open| self.hears(&window, open));
        Err(failed(if hears { OPENS } else { NOT_NOW }))
    }

    pub(crate) fn give(&mut self, of: &Control, path: &str) -> Result<Receipt, Receipt> {
        // That a website asks for a file is told only to whom may be there.
        if self.seen.file_windows.iter().any(|w| !self.hears(w, of)) {
            return Err(match self.judge(Action::Press(of.clone()), None) {
                Verdict::Never(no) => self.refused(no),
                _ => failed(NOT_NOW),
            });
        }
        let given = match self.opens(of.id) {
            Some(_) => self.open_with(of, path, false),
            None if !self.seen.file_windows.is_empty() => Err(failed(OTHER)),
            None => self.bring(of, path),
        };
        // It was for this one press.
        self.table.with = None;
        // What was asked has the path that a link leads to, and says which of the two it was about.
        given.map_err(|no| match no {
            Receipt::Refused(why) => Receipt::Refused(why.seeing(Vec::new())),
            no => no,
        })
    }

    /// Presses the page's button, and has the window that comes of it open the file.
    fn bring(&mut self, of: &Control, path: &str) -> Result<Receipt, Receipt> {
        let one = self.watch.hands.attaches(path);
        self.table.with = one.then(|| With::new(self.table, &self.watch.app, of, path));
        self.carry_out(&|run| Ok(Action::Press(run.able(of.clone())?)))?;
        let with = self.table.with.take();
        let open = match self.window_of(of) {
            Err(no @ Receipt::Failed(_)) if one => {
                return Err(no.because(Some(format!("{PRESSED} A window for files can still be open."))));
            }
            came => came?,
        };
        self.table.with = with.and_then(|with| with.opened(open.id));
        let first = self.opens(open.id).and_then(|w| w.files.clone());
        let given = self.open_with(&open, path, one);
        if one { given.map_err(|no| self.tidied(no, open.id, &first, path)) } else { given }
    }

    /// The button that opens in the window that this one of the page brings, once it has come.
    fn window_of(&mut self, of: &Control) -> Result<Control, Receipt> {
        self.watch.awaits(&of.place);
        let pressed = self.watch.now();
        let (appear, last) = (self.watch.limits.appear, pressed + self.watch.limits.open);
        let mut end = pressed + appear;
        loop {
            // Bringing up its first one, an app can answer nothing for seconds.
            let began = self.watch.now();
            let hangs = self.look(Scope::Visible).is_err();
            let now = self.watch.now();
            let its = |w: &&FileWindow| w.page.as_ref() == Some(&of.place);
            let button = self.seen.file_windows.iter().find(its).and_then(|w| self.seen.get(w.open));
            if let Some(button) = button {
                return Ok(button.clone());
            }
            if hangs && now >= last {
                return Err(Receipt::Sent(Reason::new(LATE).done().stopping()));
            }
            if now < last && (hangs || now.since(began) >= appear) {
                // The window can only come once the app answers again.
                end = now + appear;
            } else if now >= end {
                let why = match self.seen.file_windows.first() {
                    None => NONE,
                    Some(w) if self.hears(w, of) => UNTOLD,
                    Some(_) => CAME,
                };
                return Err(Receipt::Sent(Reason::new(why).done().stopping()));
            }
            self.watch.pause(end)?;
        }
    }

    /// Has the window of this button show the file, and presses it. `ours` is whether our press brought that window, and it
    /// can be brought to a file without a field.
    fn open_with(&mut self, open: &Control, path: &str, ours: bool) -> Result<Receipt, Receipt> {
        let files = self.put(open, path, ours)?;
        let noted = self.noted.len();
        // The person can choose another one until the very press.
        let receipt = self.do_and_see(&|run| match run.opens(open.id) {
            // The page that asked is gone, and another is where it was.
            Some(FileWindow { page: Some(page), .. })
                if run.seen.controls.iter().all(|c| c.place != *page) =>
            {
                Err(failed(MOVED))
            }
            Some(w) if w.files == files && run.table.with.as_ref().is_none_or(|with| with.shows(w)) => {
                if run.table.with.as_ref().is_some_and(|with| !with.is_there()) {
                    return Err(failed(SWAPPED));
                }
                Ok(Action::Press(run.able(run.seen.get(open.id).unwrap_or(open).clone())?))
            }
            _ => Err(failed(if ours { ANOTHER } else { NOT_IT })),
        })?;
        // The agent never hears where its path leads.
        if let Some([real]) = files.as_deref() {
            self.noted[noted..].iter_mut().for_each(|(_, said)| *said = said.replace(real, path));
        }
        Ok(receipt)
    }

    /// What is said once the page's button was pressed and nothing opened. The window it brought is closed again, unless it
    /// may be the person's by now. After a stop nothing more is done, that neither. `first` is what it showed as it came.
    fn tidied(&mut self, no: Receipt, open: Id, first: &Option<Vec<String>>, path: &str) -> Receipt {
        self.cancel(open, first, path);
        let there = match self.look(Scope::Visible) {
            Err(_) => " Its window for files can still be open.",
            Ok(()) if self.opens(open).is_some() => " Its window for files is still open.",
            Ok(()) => " Its window for files is closed.",
        };
        no.because(Some(format!("{PRESSED}{there}")))
    }

    fn cancel(&mut self, open: Id, first: &Option<Vec<String>>, path: &str) {
        let theirs = self.watch.person().front.theirs == Some(self.watch.app.run);
        if theirs || self.look(Scope::Visible).is_err() {
            return;
        }
        let Some(window) = self.opens(open) else { return };
        // Whoever has chosen something else in there is using it.
        let chose = window.files.is_some() && window.files != *first && !shows(window, path);
        let refuses = |c: &&Control| {
            let its = c.id != open && Some(c.id) != window.field;
            its && window.holds(c, &self.seen) && window.asks_with(c, &self.seen)
        };
        let Some(button) = self.seen.controls.iter().find(refuses).filter(|_| !chose).cloned() else {
            return;
        };
        self.table.tidies = Some(button.id);
        let done = self.carry_out(&|_| Ok(Action::Press(button.clone())));
        self.table.tidies = None;
        if done.is_err() {
            return;
        }
        let end = self.watch.now() + self.watch.limits.prove;
        while self.look(Scope::Visible).is_ok() && self.opens(open).is_some() && self.watch.now() < end {
            let _ = self.watch.pause(end);
        }
    }

    /// What to do next where the rows have to be clicked, ready to be used: the last part of the path that shows and isn't
    /// chosen yet. A row can be another one of that name. What opens in the end is compared with the whole path.
    fn next(&self, window: &FileWindow, open: &Control, path: &str) -> String {
        let refs = self.refs.borrow();
        let part = |part: &str| {
            let is = |c: &&Control| !c.selected && c.label.split(" · ").next() == Some(part);
            let mut rows = self.told.controls.iter().filter(is);
            rows.find(|c| window.rows.contains(&c.id) || window.folders.contains(&c.id))
        };
        let click = path.rsplit(['/', '\\']).filter(|name| !name.is_empty()).find_map(part);
        let click = click.map(|c| json!({ "do": "click", "target": refs.called(c) }));
        let first = click.map_or_else(|| FIRST.to_owned(), |step| format!(" Next: {step}, and then"));
        let again = json!({ "do": "choose", "target": refs.called(open), "text": path });
        format!("{ROWS}{first} {again}, which says what comes next or opens it.")
    }

    /// Has the window show that file and no other, and says which files its button would open then.
    fn put(&mut self, open: &Control, path: &str, ours: bool) -> Result<Option<Vec<String>>, Receipt> {
        let window = self.opens(open.id).ok_or_else(|| failed(NOT_IT))?;
        let Some(field) = window.field else {
            return match shows(window, path) {
                true => Ok(window.files.clone()),
                false if ours => self.brought_to(open, path),
                false => Err(failed(self.next(window, open, path))),
            };
        };
        let at = self.seen.get(field).ok_or_else(|| failed(NOT_IT))?.clone();
        self.carry_out(&|_| Ok(Action::Write(at.clone(), path.to_owned())))?;
        let end = self.watch.now() + self.watch.limits.prove;
        loop {
            self.look(Scope::Visible)?;
            let files = self.opens(open.id).ok_or_else(|| failed(NOT_IT))?.files.clone();
            if files.is_some() && self.seen.get(field).is_some_and(|c| c.value == path) {
                return Ok(files);
            }
            if self.watch.now() >= end {
                return Err(failed(NOT_IT));
            }
            self.watch.pause(end)?;
        }
    }

    /// Has a window without a field go to the file, which can take several goes.
    fn brought_to(&mut self, open: &Control, path: &str) -> Result<Option<Vec<String>>, Receipt> {
        let end = self.watch.now() + DOWN;
        loop {
            let to = |run: &mut Run<'_>| run.seen.get(open.id).unwrap_or(open).clone();
            let there = self.carry_out(&|run| Ok(Action::Write(to(run), path.to_owned())))?.answer;
            self.look(Scope::Visible)?;
            let window = self.opens(open.id).ok_or_else(|| failed(ANOTHER))?;
            if there == Answer::Told && shows(window, path) {
                return Ok(window.files.clone());
            }
            if self.watch.now() >= end {
                return Err(failed(NOT_FOUND));
            }
            self.watch.pause(end)?;
        }
    }
}

/// Whether this one would open that file and no other. It tells it with links followed, and written as on the disk.
fn shows(window: &FileWindow, path: &str) -> bool {
    // The agent never hears where its path leads.
    let leads = |file: &str| Path::new(path).canonicalize().is_ok_and(|it| it == Path::new(file));
    matches!(window.files.as_deref(), Some([file]) if file == path || leads(file))
}
