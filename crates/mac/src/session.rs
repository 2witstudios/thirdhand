//! What is known of one running app, and reading its windows.

use std::cell::RefCell;
use std::collections::HashMap;

use hands::{File, Id, Moment, Scope, Trouble, View};
use objc2_foundation::{NSString, NSURL};

use crate::ax::{El, Lost, Names, Value};
use crate::clock;
use crate::walk::{self, Facts, Kept, Rows, Tree};

/// Asked of everything in a window, in the order of [`Asking::facts`].
const FACTS: [&str; 10] = [
    "AXRole",
    "AXSubrole",
    "AXTitle",
    "AXDescription",
    "AXPlaceholderValue",
    "AXHelp",
    "AXValue",
    "AXEnabled",
    "AXSelected",
    "AXChildren",
];

pub(crate) struct Session {
    app: El,
    kept: Kept<El>,
    facts: Names,
    rows: Names,
    top: Names,
    window: Names,
}

impl Session {
    pub(crate) fn new(pid: i32) -> Session {
        Session {
            app: El::app(pid),
            kept: Kept::new(),
            facts: Names::new(&FACTS),
            rows: Names::new(&["AXRows", "AXVisibleRows"]),
            top: Names::new(&["AXFocusedWindow", "AXWindows", "AXFocusedUIElement"]),
            window: Names::new(&["AXRole", "AXDefaultButton", "AXDocument"]),
        }
    }

    pub(crate) fn read(&mut self, scope: Scope, until: Moment) -> Result<View, Trouble> {
        let at = clock::now();
        let top = self.app.ask(&self.top, until).map_err(trouble)?;
        let [in_use, windows, focus] = &top[..] else { return Err(Trouble::Hung) };
        let mut roots: Vec<El> = in_use.element().into_iter().collect();
        roots.extend(windows.elements().into_iter().filter(|w| Some(w) != in_use.element().as_ref()));

        let (mut default, mut files) = (None, Vec::new());
        let mut real = Vec::new();
        for w in roots {
            let about = match w.ask(&self.window, until) {
                Err(Lost::Late) => return Err(Trouble::Hung),
                Err(_) => continue,
                Ok(about) => about,
            };
            let [role, button, document] = &about[..] else { continue };
            // Finder counts its desktop among its windows.
            if !matches!(role.text().as_str(), "AXWindow" | "AXSheet") {
                continue;
            }
            if real.is_empty() {
                default = button.element();
            }
            files.extend(file(&document.text()));
            real.push(w);
        }

        let asking = Asking { facts: &self.facts, rows: &self.rows, until, ahead: RefCell::default() };
        let (controls, cut) = walk::read(&asking, &mut self.kept, &real, scope).map_err(trouble)?;
        let focus = self.focus(focus);
        let default = default.map(|b| self.kept.id(&b, false));
        Ok(View { at, controls, focus, default, files, cut })
    }

    /// The number of what has the cursor. One that is nowhere if the app couldn't say.
    fn focus(&mut self, focus: &Value) -> Option<Id> {
        match focus.element() {
            Some(el) => Some(self.kept.id(&el, false)),
            None => focus.unclear().then_some(Id(0)),
        }
    }
}

/// Why a window couldn't be read.
fn trouble(lost: Lost) -> Trouble {
    match lost {
        Lost::Late => Trouble::Hung,
        Lost::Gone => Trouble::Gone,
        Lost::Nothing | Lost::Unclear => Trouble::Cannot("the app doesn't say what its windows show"),
    }
}

/// The file a window says it shows.
fn file(document: &str) -> Option<File> {
    let url = NSURL::URLWithString(&NSString::from_str(document)).filter(|u| u.isFileURL())?;
    let path = url.path()?.to_string();
    let written = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
    Some(File { path, written: clock::written(written) })
}

/// Asks the real app, until then.
struct Asking<'a> {
    facts: &'a Names,
    rows: &'a Names,
    until: Moment,
    /// What was told ahead of being asked.
    ahead: RefCell<HashMap<El, Facts<El>>>,
}

/// These say what sort they are only if there is something to say, and none can hold a secret.
const PLAIN: [&str; 5] = ["AXCell", "AXGroup", "AXImage", "AXRow", "AXStaticText"];

/// Makes sense of the answers to [`FACTS`].
fn facts(all: &[Value]) -> Option<Facts<El>> {
    let [role, subrole, names @ .., value, enabled, selected, children] = all else { return None };
    Some(Facts {
        role: role.text(),
        subrole: subrole.text(),
        label: names.iter().map(Value::text).find(|n| !n.is_empty()).unwrap_or_default(),
        value: value.text(),
        disabled: enabled.flag() == Some(false),
        selected: selected.flag() == Some(true),
        unclear: role.unclear() || subrole.unclear(),
        children: children.elements(),
    })
}

/// The same from an answer about many things, which leaves out what it doesn't know without saying why. So
/// what may hold a secret, or have more in it than was told, isn't taken from there.
fn sure(all: &[Value]) -> Option<Facts<El>> {
    let [_, subrole, .., children] = all else { return None };
    let (sortless, short) = (subrole.missing(), children.missing());
    facts(all).filter(|f| !short && (!sortless || PLAIN.contains(&f.role.as_str())))
}

impl Tree for Asking<'_> {
    type El = El;

    fn facts(&self, el: &El) -> Result<Facts<El>, Lost> {
        if let Some(told) = self.ahead.borrow_mut().remove(el) {
            return Ok(told);
        }
        facts(&el.ask(self.facts, self.until)?).ok_or(Lost::Unclear)
    }

    fn ahead(&self, el: &El) {
        let told = el.ask_whole(self.facts, self.until);
        clock::trace(&format!("a row out of view: {} things told at once", told.len()));
        *self.ahead.borrow_mut() = told.into_iter().filter_map(|(el, all)| Some((el, sure(&all)?))).collect();
    }

    fn rows(&self, el: &El) -> Result<Rows<El>, Lost> {
        let both = el.ask(self.rows, self.until)?;
        let [all, view] = &both[..] else { return Err(Lost::Unclear) };
        let rows = Rows { all: all.elements(), in_view: view.elements() };
        clock::trace(&format!("a table: {} rows, {} of them in view", rows.all.len(), rows.in_view.len()));
        Ok(rows)
    }
}
