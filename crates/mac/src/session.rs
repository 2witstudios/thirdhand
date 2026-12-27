//! What is known of one running app, and reading its windows.

use std::cell::RefCell;
use std::collections::HashMap;

use hands::{Control, File, Id, Moment, Scope, Trouble, View};
use objc2_foundation::{NSString, NSURL};

use crate::act::No;
use crate::ax::{El, Lost, Names, Value};
use crate::ears::Ears;
use crate::wake::Wake;
use crate::walk::{self, Facts, Kept, Rows, Tree};
use crate::{clock, quirks};

/// Asked of everything in a window, in the order of [`facts`].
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
/// Asked as well, last, where something left out without a word that it is of no special sort, as pages do.
const NAME_OF_SORT: &str = "AXRoleDescription";
/// Asked of a window as well, in the same question.
const WINDOW: [&str; 2] = ["AXDefaultButton", "AXDocument"];

pub(crate) struct Session {
    pub(crate) pid: i32,
    pub(crate) app: El,
    pub(crate) ears: Ears,
    /// The system's name for it.
    key: String,
    wake: Wake,
    kept: Kept<El>,
    /// Without the name of its sort, and with it.
    facts: [Names; 2],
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
            wake: Wake::default(),
            kept: Kept::new(),
            facts: [Names::new(&FACTS), Names::new(&[&FACTS[..], &[NAME_OF_SORT]].concat())],
            rows: Names::new(&["AXRows", "AXVisibleRows"]),
            top: Names::new(&["AXFocusedWindow", "AXWindows", "AXFocusedUIElement"]),
            window: Names::new(&[&FACTS[..], &WINDOW].concat()),
            sorts: RefCell::default(),
        }
    }

    pub(crate) fn read(&mut self, scope: Scope, until: Moment) -> Result<View, Trouble> {
        clock::trace("to read");
        self.wake.ask(&self.app, &self.key, until);
        let at = clock::now();
        let top = self.app.ask(&self.top, until).map_err(trouble)?;
        let [in_use, windows, focus] = &top[..] else { return Err(Trouble::Hung) };
        let mut roots: Vec<El> = in_use.element().into_iter().collect();
        roots.extend(windows.elements().into_iter().filter(|w| Some(w) != in_use.element().as_ref()));

        let (mut default, mut files) = (None, Vec::new());
        let (mut real, mut ahead) = (Vec::new(), HashMap::new());
        for w in roots {
            let about = match w.ask(&self.window, until) {
                Err(Lost::Late) => return Err(Trouble::Hung),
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

        clock::trace(&format!("{} windows known", real.len()));
        let asking = Asking {
            facts: &self.facts,
            rows: &self.rows,
            sorts: &self.sorts,
            until,
            ahead: RefCell::new(ahead),
        };
        let (controls, cut) = walk::read(&asking, &mut self.kept, &real, scope).map_err(trouble)?;
        let focus = self.focus(focus);
        let default = default.map(|b| self.kept.id(&b, false));
        clock::trace("read");
        self.listen(until);
        let view = View { at, controls, focus, default, files, cut };
        if self.wake.waits(&view) { Err(Trouble::Hung) } else { Ok(view) }
    }

    /// Has the app say what happens in it from now on.
    pub(crate) fn listen(&mut self, until: Moment) {
        self.ears.listen(&self.app, until);
    }

    /// What a read would tell of this, if anything.
    pub(crate) fn told(&mut self, el: &El, until: Moment) -> Result<Option<Control>, No> {
        let (facts, rows, sorts) = (&self.facts, &self.rows, &self.sorts);
        let asking = Asking { facts, rows, sorts, until, ahead: RefCell::default() };
        match walk::again(&asking, &mut self.kept, el) {
            Ok(now) => Ok(Some(now)),
            Err(Lost::Late) => Err(No::Hung),
            Err(_) => Ok(None),
        }
    }

    /// The control that was judged, if it still is what it was then.
    pub(crate) fn same(&mut self, c: &Control, until: Moment) -> Result<El, No> {
        let el = self.kept.el(c.id).ok_or(No::Gone)?;
        let now = self.told(&el, until)?.ok_or(No::Gone)?;
        if now.disabled {
            return Err(No::Disabled);
        }
        let is = |c: &Control| (c.role, c.secure, c.of);
        if is(&now) != is(c) || now.label != c.label || now.place != c.place {
            return Err(No::Changed);
        }
        Ok(el)
    }

    /// The menu of its own that this has, as a list has.
    pub(crate) fn menu_of(&self, el: &El, until: Moment) -> Option<El> {
        let inside = el.get("AXChildren", until).ok()?.elements();
        inside.into_iter().find(|c| c.get("AXRole", until).is_ok_and(|r| r.text() == "AXMenu"))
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

    /// Whose options are told from now on.
    pub(crate) fn unfolded(&mut self, of: Option<Id>) {
        self.kept.unfolded = of;
    }

    /// Whether the cursor is in a password field, or in something that can't say.
    pub(crate) fn in_password(&self, until: Moment) -> Result<bool, No> {
        let focus = match self.app.get("AXFocusedUIElement", until) {
            Err(Lost::Nothing) => return Ok(false),
            focus => focus?,
        };
        let Some(el) = focus.element() else { return Ok(false) };
        let all = el.ask(&self.facts[0], until)?;
        Ok(facts(&all)
            .is_none_or(|f| f.subrole == SECRET || (f.unclear && FIELDS.contains(&f.role.as_str()))))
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
        self.wake.rest(&self.app, clock::now() + quirks::LAST_WORD);
    }
}

/// Why a window couldn't be read.
pub(crate) fn trouble(lost: Lost) -> Trouble {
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
    facts: &'a [Names; 2],
    rows: &'a Names,
    sorts: &'a RefCell<Sorts>,
    until: Moment,
    /// What was told ahead of being asked.
    ahead: RefCell<HashMap<El, Facts<El>>>,
}

/// These may hold a secret.
const FIELDS: [&str; 3] = ["AXTextField", "AXTextArea", "AXComboBox"];

const SECRET: &str = "AXSecureTextField";

/// Makes sense of the answers to [`FACTS`].
fn facts(all: &[Value]) -> Option<Facts<El>> {
    let [role, subrole, names @ .., value, enabled, selected, children] = all.get(..FACTS.len())? else {
        return None;
    };
    Some(Facts {
        role: role.text(),
        subrole: subrole.text(),
        label: names.iter().map(Value::text).find(|n| !n.is_empty()).unwrap_or_default(),
        value: value.text(),
        // Asked for by itself, since only pages have one.
        address: String::new(),
        disabled: enabled.flag() == Some(false),
        selected: selected.flag() == Some(true),
        unclear: role.unclear() || subrole.unclear(),
        children: children.elements(),
    })
}

/// What an app calls its fields, in the language it speaks, and whether every one of that name was plain.
#[derive(Default)]
struct Sorts {
    plain: HashMap<String, bool>,
    /// Whether anything here left its sort out, so that the names are worth asking for.
    left_out: bool,
}

impl Sorts {
    /// Learns from a field that was asked by itself. Only what it said clearly makes its name one for plain
    /// fields, and one for a password with the same name undoes that for good.
    fn learn(&mut self, all: &[Value]) {
        let ([role, subrole, ..], Some(name)) = (all, all.get(FACTS.len())) else { return };
        let name = name.text();
        if name.is_empty() || !FIELDS.contains(&role.text().as_str()) {
            return;
        }
        let plain = !role.unclear() && !subrole.unclear() && subrole.text() != SECRET;
        *self.plain.entry(name).or_insert(plain) &= plain;
    }

    fn plain(&self, name: &str) -> bool {
        self.plain.get(name) == Some(&true)
    }

    /// Makes sense of an answer about many things. That leaves out, without a word, that a field is of no special
    /// sort (Chrome does so for every one), and it could as well be leaving out that it is for a password. So such a
    /// field counts only if the app calls it what it calls its plain ones.
    fn sure(&self, all: &[Value]) -> Option<Facts<El>> {
        let named = || all.get(FACTS.len()).is_some_and(|name| self.plain(&name.text()));
        facts(all).filter(|f| !f.role.is_empty() && (!Sorts::left_out(all) || named()))
    }

    /// Whether this is a field that says nothing of its sort, not even that it has none.
    fn left_out(all: &[Value]) -> bool {
        let field = all.first().is_some_and(|role| FIELDS.contains(&role.text().as_str()));
        field && all.get(1).is_none_or(Value::missing)
    }
}

impl Asking<'_> {
    fn names(&self) -> &Names {
        &self.facts[usize::from(self.sorts.borrow().left_out)]
    }

    /// Adds where a page is from. One that can't say has none, and then its website can't be told.
    fn with_address(&self, el: &El, mut about: Facts<El>) -> Result<Facts<El>, Lost> {
        if about.role == "AXWebArea" {
            match el.get("AXURL", self.until) {
                Ok(address) => about.address = address.text(),
                Err(Lost::Late) => return Err(Lost::Late),
                Err(_) => {}
            }
        }
        Ok(about)
    }
}

impl Tree for Asking<'_> {
    type El = El;

    fn facts(&self, el: &El) -> Result<Facts<El>, Lost> {
        if let Some(told) = self.ahead.borrow_mut().remove(el) {
            return Ok(told);
        }
        let all = el.ask(self.names(), self.until)?;
        self.sorts.borrow_mut().learn(&all);
        self.with_address(el, facts(&all).ok_or(Lost::Unclear)?)
    }

    fn ahead(&self, el: &El) {
        let told = el.ask_whole(self.names(), self.until);
        // One for a password is always told as one, so a name it shares with plain fields is found out here too.
        for (_, about) in told.iter().filter(|(_, about)| about.get(1).is_some_and(|sort| !sort.missing())) {
            self.sorts.borrow_mut().learn(about);
        }
        if told.iter().any(|(_, about)| Sorts::left_out(about)) {
            self.sorts.borrow_mut().left_out = true;
        }
        let (all, mut sure) = (told.len(), HashMap::new());
        for (el, about) in told {
            let about = self.sorts.borrow().sure(&about);
            if let Some(about) = about.and_then(|about| self.with_address(&el, about).ok()) {
                sure.insert(el, about);
            }
        }
        clock::trace(&format!("{all} things told at once, {} to be asked again", all - sure.len()));
        self.ahead.borrow_mut().extend(sure);
    }

    fn parent(&self, el: &El) -> Result<El, Lost> {
        el.get("AXParent", self.until)?.element().ok_or(Lost::Nothing)
    }

    fn rows(&self, el: &El) -> Result<Rows<El>, Lost> {
        let both = el.ask(self.rows, self.until)?;
        let [all, view] = &both[..] else { return Err(Lost::Unclear) };
        let rows = Rows { all: all.elements(), in_view: view.elements() };
        clock::trace(&format!("a table: {} rows, {} of them in view", rows.all.len(), rows.in_view.len()));
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use objc2_application_services::AXError;

    use super::*;

    /// What a field of this name says, with this for its sort and "words" in it.
    fn field(sort: Value, name: &str) -> Vec<Value> {
        let mut all = vec![Value::of(Some("AXTextField")), sort];
        all.extend((2..FACTS.len()).map(|n| Value::of((FACTS[n] == "AXValue").then_some("words"))));
        all.push(Value::of(Some(name)));
        all
    }

    #[test]
    fn a_field_that_leaves_out_its_sort_counts_only_by_a_plain_fields_name() {
        let mut sorts = Sorts::default();
        let silent = |name| field(Value::of(None), name);
        assert!(sorts.sure(&silent("text field")).is_none(), "nothing is known yet");
        // It couldn't say, so nothing is learnt from it.
        sorts.learn(&field(Value::why(AXError::CannotComplete), "odd"));
        assert!(sorts.sure(&silent("odd")).is_none());
        sorts.learn(&field(Value::why(AXError::AttributeUnsupported), "text field"));
        assert_eq!(sorts.sure(&silent("text field")).map(|f| f.value), Some("words".into()));
        sorts.learn(&field(Value::of(Some(SECRET)), "secure text field"));
        assert!(sorts.sure(&silent("secure text field")).is_none());
        assert!(sorts.sure(&silent("")).is_none());
        // One for a password goes by the same name: no longer to be trusted, whatever comes after.
        sorts.learn(&field(Value::of(Some(SECRET)), "text field"));
        sorts.learn(&field(Value::why(AXError::AttributeUnsupported), "text field"));
        assert!(sorts.sure(&silent("text field")).is_none());
        // One that says its sort is known by that.
        assert!(sorts.sure(&field(Value::of(Some(SECRET)), "text field")).is_some());
    }
}
