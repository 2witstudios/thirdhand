//! A file for a website in one step: its button is pressed, the file is put into the system's window for files, and that
//! is told to open it. The person is asked as for any step that gives a file.

use std::path::Path;

use serde_json::json;

use crate::chord::Stays;
use crate::guard::Verdict;
use crate::handing;
use crate::hands::{Action, Kind, Scope};
use crate::place::Place;
use crate::receipt::{Reason, Receipt, failed};
use crate::run::{MOVED, Run};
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
const ROWS_ONLY: &str = "A window for files is open, and only its rows and the buttons that open and cancel are used in it, so \
    nothing was done.";
const NOT_IT: &str =
    "The window for files doesn't show that file, so nothing was opened, and the window is still open.";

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

    /// In a window that takes no path only what is known to open no file and to change none goes: nobody could be told which one, and for
    /// which website. A menu there renames a file, or puts it into the Trash.
    pub(crate) fn opens_none(&mut self, action: Action) -> Result<Action, Receipt> {
        let Some(window) = self.seen.file_windows.iter().find(|w| w.field.is_none()) else {
            return Ok(action);
        };
        let cursor = self.seen.focus.and_then(|id| self.seen.get(id));
        let page = cursor.is_some_and(Control::in_page);
        let lists = |c: &Control| c.role == Role::Row || c.role.writes() || !c.role.acts();
        let inside =
            |c: &Control| self.seen.dialog(window.open).is_some_and(|all| all.iter().any(|o| o.id == c.id));
        let chooses = |c: &Control| c.role == Role::Row || window.asks_with(c, &self.seen);
        let (goes, why) = match &action {
            Action::Keys(chord, _) if !page => match chord.stays() {
                Some(Stays::Moves) => (true, OPENS),
                Some(_) => (cursor.is_none_or(lists), OPENS),
                None => (false, OPENS),
            },
            Action::Menu(_) => (page, OPENS),
            Action::Open(c) => (!inside(c), OPENS),
            // The platform knows which of its fields holds no file's name.
            Action::Keys(..) | Action::Focus(_) | Action::Write(..) | Action::Fold(_) => (true, ROWS_ONLY),
            other => match other.control().filter(|c| !c.in_page()) {
                Some(c) if inside(c) => {
                    let presses = matches!(other, Action::Press(_)) && chooses(c);
                    (presses || handing::withheld(other, &self.seen).is_some(), ROWS_ONLY)
                }
                c => (c.is_none_or(|c| c.role != Role::MenuItem), ROWS_ONLY),
            },
        };
        if goes {
            return Ok(action);
        }
        // Whether they may use the button, and not whether this key.
        let window = window.clone();
        self.table.chord = None;
        let hears = self.seen.get(window.open).is_some_and(|open| self.hears(&window, open));
        Err(failed(if hears { why } else { NOT_NOW }))
    }

    pub(crate) fn give(&mut self, of: &Control, path: &str) -> Result<Receipt, Receipt> {
        // That a website asks for a file is told only to whom may be there.
        if self.seen.file_windows.iter().any(|w| !self.hears(w, of)) {
            return Err(match self.judge(Action::Press(of.clone()), None) {
                Verdict::Never(no) => self.refused(no),
                _ => failed(NOT_NOW),
            });
        }
        let mut open = of.clone();
        if self.opens(of.id).is_none() {
            if !self.seen.file_windows.is_empty() {
                return Err(failed(OTHER));
            }
            self.carry_out(&|run| Ok(Action::Press(run.able(of.clone())?)))?;
            self.watch.awaits(&of.place);
            let pressed = self.watch.now();
            let (appear, last) = (self.watch.limits.appear, pressed + self.watch.limits.open);
            let mut end = pressed + appear;
            open = loop {
                // Bringing up its first one, an app can answer nothing for seconds.
                let began = self.watch.now();
                let hangs = self.look(Scope::Visible).is_err();
                let now = self.watch.now();
                let its = |w: &&FileWindow| w.page.as_ref() == Some(&of.place);
                let button = self.seen.file_windows.iter().find(its).and_then(|w| self.seen.get(w.open));
                if let Some(button) = button {
                    break button.clone();
                }
                if hangs && now >= last {
                    return Ok(Receipt::Sent(Reason::new(LATE).done().stopping()));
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
                    return Ok(Receipt::Sent(Reason::new(why).done().stopping()));
                }
                self.watch.pause(end)?;
            };
        }
        let files = self.put(&open, path)?;
        // The person can choose another one until the very press.
        self.do_and_see(&|run| match run.opens(open.id) {
            // The page that asked is gone, and another is where it was.
            Some(FileWindow { page: Some(page), .. })
                if run.seen.controls.iter().all(|c| c.place != *page) =>
            {
                Err(failed(MOVED))
            }
            Some(w) if w.files == files => {
                Ok(Action::Press(run.able(run.seen.get(open.id).unwrap_or(&open).clone())?))
            }
            _ => Err(failed(NOT_IT)),
        })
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
    fn put(&mut self, open: &Control, path: &str) -> Result<Option<Vec<String>>, Receipt> {
        let window = self.opens(open.id).ok_or_else(|| failed(NOT_IT))?;
        let Some(field) = window.field else {
            // The window tells it with links followed, and written as on the disk. The agent never hears where its path leads.
            let leads = |file: &str| Path::new(path).canonicalize().is_ok_and(|it| it == Path::new(file));
            let is = matches!(window.files.as_deref(), Some([file]) if file == path || leads(file));
            return if is { Ok(window.files.clone()) } else { Err(failed(self.next(window, open, path))) };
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
}
