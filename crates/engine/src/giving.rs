//! A file for a website in one step: its button is pressed, the file is put into the system's window for files, and that
//! is told to open it. The person is asked as for any step that gives a file.

use crate::hands::{Action, Answer, Kind, Scope};
use crate::receipt::{Reason, Receipt, failed};
use crate::run::Run;
use crate::view::{Control, FileWindow, Id};

const OTHER: &str =
    "A window for files is open already. Choose the file with its button that opens, or cancel it.";
const NONE: &str = "It was pressed, and no window for files came up.";
const NOT_IT: &str =
    "The window for files doesn't show that file, so nothing was opened, and the window is still open.";

impl Run<'_> {
    /// Whether this is a file for the button of a page, or for the one that opens in a window for files.
    pub(crate) fn gives(&self, of: &Control, path: &str) -> bool {
        let whole = path.starts_with('/') || path.get(1..3) == Some(":\\");
        let button = !of.role.unfolds() && !of.role.writes() && (of.in_page() || self.opens(of.id).is_some());
        whole && button && self.watch.app.kind == Kind::Browser
    }

    /// The window for files whose button this is.
    fn opens(&self, open: Id) -> Option<&FileWindow> {
        self.seen.file_windows.iter().find(|w| w.open == open)
    }

    pub(crate) fn give(&mut self, of: &Control, path: &str) -> Result<Receipt, Receipt> {
        let mut open = of.clone();
        if self.opens(of.id).is_none() {
            if !self.seen.file_windows.is_empty() {
                return Err(failed(OTHER));
            }
            let pressed = self.do_and_see(&|_| Ok(Action::Press(of.clone())))?;
            if pressed.stops() {
                return Ok(pressed);
            }
            let end = self.watch.now() + self.watch.limits.appear;
            open = loop {
                let button = self.seen.file_windows.first().and_then(|w| self.seen.get(w.open));
                if let Some(button) = button {
                    break button.clone();
                }
                if self.watch.now() >= end {
                    return Ok(Receipt::Sent(Reason::new(NONE).done().stopping()));
                }
                self.watch.pause(end)?;
                self.look(Scope::Visible)?;
            };
        }
        self.put(&open, path)?;
        self.do_and_see(&|run| Ok(Action::Press(run.seen.get(open.id).unwrap_or(&open).clone())))
    }

    /// Has the window show that file and no other. That can take several goes, folder by folder.
    fn put(&mut self, open: &Control, path: &str) -> Result<(), Receipt> {
        let end = self.watch.now() + self.watch.limits.open;
        loop {
            let field = self.opens(open.id).ok_or_else(|| failed(NOT_IT))?.field;
            let at = self.seen.get(field.unwrap_or(open.id)).unwrap_or(open).clone();
            let done = self.carry_out(&|_| Ok(Action::Write(at.clone(), path.to_owned())))?.answer;
            self.look(Scope::Visible)?;
            let there = match field {
                Some(field) => self.seen.get(field).is_some_and(|c| c.value == path),
                None => done == Answer::Told,
            };
            if there && self.opens(open.id).is_some_and(|w| w.files.is_some()) {
                return Ok(());
            }
            if self.watch.now() >= end {
                return Err(failed(NOT_IT));
            }
            self.watch.pause(end)?;
        }
    }
}
