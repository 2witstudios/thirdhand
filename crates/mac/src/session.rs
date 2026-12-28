//! What is known of one running app, and reading its windows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use engine::hands::{Moment, Scope, Trouble};
use engine::view::{Control, File, Id, Role, View};
use objc2_foundation::{NSString, NSURL};

use crate::act::No;
use crate::allowed::NOT_ALLOWED;
use crate::asking::{Asking, Early, FACTS, FIELDS, Questions, SECRET, Sorts, facts};
use crate::ax::{El, Lost, Names, Value};
use crate::ears::Ears;
use crate::menus::Known;
use crate::wake::Wake;
use crate::walk::{self, Kept, Wrote};
use crate::{apps, clock, front, quirks};

/// Asked of a window as well, in the same question.
const WINDOW: [&str; 2] = ["AXDefaultButton", "AXDocument"];

const SAFARI: &str = "com.apple.Safari";

pub(crate) struct Session {
    pub(crate) pid: i32,
    pub(crate) app: El,
    pub(crate) ears: Ears,
    /// The system's name for it.
    key: String,
    pub(crate) menus: Known,
    /// What waits for the front to be clicked, and since when.
    pub(crate) aimed: Option<(Id, Moment)>,
    /// The window of what was used last, and all there were then.
    works_in: Option<(El, Vec<El>)>,
    wake: Wake,
    kept: Kept<El>,
    /// When a step last wrote something.
    wrote: Moment,
    /// When its process began.
    began: apps::Began,
    questions: Arc<Questions>,
    rows: Names,
    top: Names,
    window: Names,
    sorts: RefCell<Sorts>,
}

impl Session {
    pub(crate) fn new(pid: i32, key: &str) -> Session {
        Session {
            pid,
            app: El::app(pid),
            ears: Ears::new(pid),
            key: key.to_owned(),
            menus: Known::default(),
            aimed: None,
            works_in: None,
            wake: Wake::default(),
            kept: Kept::new(),
            wrote: Moment::default(),
            began: apps::started(pid),
            questions: Arc::new(Questions::new()),
            rows: Names::new(&["AXRows", "AXVisibleRows"]),
            top: Names::new(&["AXFocusedWindow", "AXWindows", "AXFocusedUIElement"]),
            window: Names::new(&[&FACTS[..], &WINDOW].concat()),
            sorts: RefCell::default(),
        }
    }

    pub(crate) fn read(&mut self, scope: Scope, until: Moment) -> Result<View, Trouble> {
        clock::trace_read(|| "to read".to_owned());
        self.forget_wrote();
        self.wake.ask(&self.app, &self.key, until);
        let at = clock::now();
        let sorts = &self.sorts;
        let early = self.kept.next().map(|w| Early::ask(w, &self.questions, &sorts.borrow(), until));
        let asked = clock::now();
        let top = self.app.ask(&self.top, until);
        // The time is given to macOS with each question, and it doesn't always keep to it.
        let late = clock::now().since(until);
        if late > Duration::from_millis(20) {
            clock::trace(&format!(
                "{late:?} late, asked its windows {:?} before the end",
                until.since(asked)
            ));
        }
        let top = top.map_err(trouble)?;
        clock::trace_read(|| "told which windows".to_owned());
        let [in_use, windows, focus] = &top[..] else { return Err(Trouble::Hung) };
        let roots = roots(in_use, windows);

        let (mut default, mut files) = (None, Vec::new());
        let (mut real, mut ahead) = (Vec::new(), HashMap::new());
        for w in roots {
            let about = match w.ask(&self.window, until) {
                Err(lost @ (Lost::Late | Lost::Refused)) => return Err(trouble(lost)),
                Err(_) => continue,
                Ok(about) => about,
            };
            let Some((of_all, [button, document])) = about.split_last_chunk() else { continue };
            let Some(about) = facts(of_all) else { continue };
            // Finder counts its desktop among its windows.
            if !matches!(about.role.as_str(), "AXWindow" | "AXSheet") {
                continue;
            }
            if real.is_empty() {
                default = button.element();
            }
            files.extend(file(&document.text()));
            ahead.insert(w.clone(), about);
            real.push(w);
        }

        clock::trace_read(|| format!("{} windows known", real.len()));
        let asking = Asking {
            questions: &self.questions,
            rows: &self.rows,
            sorts: &self.sorts,
            until,
            ahead: RefCell::new(ahead),
            early: RefCell::new(early),
        };
        let (controls, cut, loading) = walk::read(&asking, &mut self.kept, &real, scope).map_err(trouble)?;
        let focus = self.focus(focus);
        let default = default.map(|b| self.kept.id(&b, false));
        clock::trace_read(|| "read".to_owned());
        self.listen(until);
        let mut view = View { at, controls, focus, default, files, cut, loading };
        view.loading |=
            self.wake.waits(&view, || self.key == SAFARI && brings_a_page(&self.kept, &view, until));
        Ok(view)
    }

    /// Has the app say what happens in it from now on.
    pub(crate) fn listen(&mut self, until: Moment) {
        self.ears.listen(&self.app, until);
    }

    /// What a read would tell of this, if anything.
    pub(crate) fn told(&mut self, el: &El, until: Moment) -> Result<Option<Control>, No> {
        self.look(el, false, until)
    }

    /// The same, and if it is to be used, nothing once its window is closed.
    fn look(&mut self, el: &El, used: bool, until: Moment) -> Result<Option<Control>, No> {
        self.forget_wrote();
        let (questions, rows, sorts) = (&self.questions, &self.rows, &self.sorts);
        let asking =
            Asking { questions, rows, sorts, until, ahead: RefCell::default(), early: RefCell::default() };
        let now = if used {
            walk::there(&asking, &mut self.kept, el, || match &self.app.ask(&self.top, until)?[..] {
                [in_use, windows, _] => Ok(roots(in_use, windows)),
                _ => Err(Lost::Late),
            })
        } else {
            walk::again(&asking, &mut self.kept, el)
        };
        match now {
            Ok(now) => Ok(Some(now)),
            Err(lost @ (Lost::Late | Lost::Refused)) => Err(lost.into()),
            Err(_) => Ok(None),
        }
    }

    /// The control that was judged, if it still is what it was then.
    pub(crate) fn same(&mut self, c: &Control, until: Moment) -> Result<El, No> {
        let el = self.kept.el(c.id).ok_or(No::Gone)?;
        let now = self.look(&el, true, until)?;
        if self.kept.el(c.id).as_ref() != Some(&el) {
            // It stands in another row of its table, or that says something else.
            clock::trace("a control isn't used: its row is another by now");
            return Err(No::Changed);
        }
        let now = now.ok_or(No::Gone)?;
        if now.disabled {
            return Err(No::Disabled);
        }
        let is = |c: &Control| (c.role, c.secure, c.of);
        if is(&now) != is(c) || now.label != c.label || now.place != c.place {
            return Err(No::Changed);
        }
        Ok(el)
    }

    /// Whether this is a list of the browser's own, which a page's other pop-ups aren't. Shut, one in Chrome has
    /// just its chosen option inside, and a menu only while it is open.
    pub(crate) fn is_browsers_list(&self, el: &El, until: Moment) -> Result<bool, No> {
        let inside = match el.get("AXChildren", until) {
            Err(Lost::Nothing) => return Ok(false),
            inside => inside?.elements(),
        };
        for c in inside {
            if matches!(c.get("AXRole", until)?.text().as_str(), "AXMenu" | "AXMenuItem") {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What the step that is being done wrote, if anything yet.
    pub(crate) fn wrote(&mut self, wrote: Option<Wrote>) {
        (self.kept.wrote, self.wrote) = (wrote, clock::now());
    }

    /// Lets go of that once it is too long ago for the app still to be showing it.
    fn forget_wrote(&mut self) {
        if clock::now().since(self.wrote) > quirks::COMES_OF_IT {
            self.kept.wrote = None;
        }
    }

    /// Whose options are told from now on, and what these were while it was open.
    pub(crate) fn unfolded(&mut self, of: Option<Id>, held: Vec<El>) {
        (self.kept.unfolded, self.kept.held) = (of, held);
    }

    /// Notes in which window something is about to be used.
    pub(crate) fn works_in(&mut self, c: &Control, until: Moment) {
        let window = self.kept.el(c.id).and_then(|el| el.get("AXWindow", until).ok()?.element());
        self.works_in = window.map(|w| (w, self.windows(until)));
    }

    /// The app's windows on this desktop. Finder counts its desktop among them.
    fn windows(&self, until: Moment) -> Vec<El> {
        let mut all = self.app.get("AXWindows", until).map(|w| w.elements()).unwrap_or_default();
        all.retain(|w| w.get("AXRole", until).is_ok_and(|r| r.text() == "AXWindow"));
        all
    }

    /// Whether this is the window we work in: `AXFocusedWindow`, which gets the keys, or `AXMainWindow`, which a menu's command is for. It
    /// may be the person's: our Tab took their cursor out of their text in another window of the same app (Chrome on macOS 15 and 26,
    /// run 52222673159). While they are in this app, one that opened since can be theirs too.
    pub(crate) fn is_ours(&self, which: &'static str, until: Moment) -> bool {
        let Some(now) = self.app.get(which, until).ok().and_then(|w| w.element()) else {
            return false;
        };
        match &self.works_in {
            Some((ours, before)) => {
                now == *ours || !self.has_the_person() && !before.is_empty() && !before.contains(&now)
            }
            // Nothing was used yet, so it is known only if there is no other.
            None => self.windows(until) == [now],
        }
    }

    /// Whether the person has this app in front, and not we.
    pub(crate) fn has_the_person(&self) -> bool {
        let now = front::now();
        front::has(self.pid) && now.app == now.theirs
    }

    /// Whether the cursor is in a password field, or in something that can't say.
    pub(crate) fn in_password(&self, until: Moment) -> Result<bool, No> {
        let focus = match self.app.get("AXFocusedUIElement", until) {
            Err(Lost::Nothing) => return Ok(false),
            focus => focus?,
        };
        let Some(el) = focus.element() else { return Ok(false) };
        let all = el.ask(&self.questions.all, until)?;
        Ok(facts(&all)
            .is_none_or(|f| f.subrole == SECRET || (f.unclear && FIELDS.contains(&f.role.as_str()))))
    }

    /// Whether a file window, a sheet or a dialog has the app's attention. A command key would be meant for that, and
    /// could reach the window behind it: Chrome's own took one and typed a path into the page's search.
    pub(crate) fn in_dialog(&self, until: Moment) -> Result<bool, No> {
        let window = match self.app.get("AXFocusedWindow", until) {
            Err(Lost::Nothing) => return Ok(false),
            window => window?,
        };
        let Some(window) = window.element() else { return Ok(false) };
        let is = |el: &El, name, one_of: &[&str]| match el.get(name, until) {
            Ok(value) => Ok(value.flag() == Some(true) || one_of.contains(&value.text().as_str())),
            Err(lost @ (Lost::Late | Lost::Refused)) => Err(No::from(lost)),
            Err(_) => Ok(false),
        };
        if is(&window, "AXRole", &["AXSheet"])?
            || is(&window, "AXModal", &[])?
            || is(&window, "AXIdentifier", &["open-panel", "save-panel"])?
        {
            return Ok(true);
        }
        let inside = match window.get("AXChildren", until) {
            Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost.into()),
            inside => inside.map(|c| c.elements()).unwrap_or_default(),
        };
        for el in inside {
            if is(&el, "AXRole", &["AXSheet"])? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The number of what has the cursor. One that is nowhere if the app couldn't say.
    fn focus(&mut self, focus: &Value) -> Option<Id> {
        match focus.element() {
            Some(el) => Some(self.kept.id(&el, false)),
            None => focus.unclear().then_some(Id(0)),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Its number may be another app's by now, which was asked for nothing.
        if self.began == apps::started(self.pid) {
            self.wake.rest(&self.app, clock::now() + quirks::LAST_WORD);
        }
    }
}

/// An app's windows, the one in use first.
fn roots(in_use: &Value, windows: &Value) -> Vec<El> {
    let first = in_use.element();
    let others = windows.elements().into_iter().filter(|w| Some(w) != first.as_ref());
    first.iter().cloned().chain(others).collect()
}

/// Whether Safari's window has the button to stop or reload a page. It has none on the start page and in an empty tab, and
/// one while a page is still to come (run 52125777032).
fn brings_a_page(kept: &Kept<El>, view: &View, until: Moment) -> bool {
    let buttons = view.controls.iter().filter(|c| c.role == Role::Button).filter_map(|c| kept.el(c.id));
    buttons.into_iter().any(|b| b.get("AXIdentifier", until).is_ok_and(|id| id.text() == "ReloadButton"))
}

/// Why a window couldn't be read.
pub(crate) fn trouble(lost: Lost) -> Trouble {
    match lost {
        Lost::Late => Trouble::Hung,
        Lost::Gone => Trouble::Gone,
        Lost::Refused => Trouble::Cannot(NOT_ALLOWED),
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
