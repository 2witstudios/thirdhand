//! What the reader asks of a real app, and how it makes sense of the answers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use engine::hands::Moment;

use crate::ax::{El, Lost, Names, Value, Whole};
use crate::clock;
use crate::drawn::WEBKIT;
use crate::walk::{Facts, Rows, Tree, Unread};

/// Asked of everything in a window, in the order of [`facts`].
pub(crate) const FACTS: [&str; 13] = [
    "AXRole",
    "AXSubrole",
    "AXTitle",
    "AXDescription",
    "AXHelp",
    "AXValue",
    "AXEnabled",
    "AXSelected",
    "AXChildren",
    "AXURL",
    // Whether a page is there whole. Asked together with what is in it: asked later, one that was only half read could
    // be done by then.
    "AXLoaded",
    // The text that it says is its name: all that SwiftUI names a form's lists by (run 52197548466).
    "AXTitleUIElement",
    MARK,
];
/// Where the text of the page begins that something is in.
const MARK: &str = "AXStartTextMarker";
/// Chrome's elements name this, and its pages don't, whatever a page says of itself.
const ELEMENTS: &str = "AXFocusableAncestor";
/// Asked after those where something left out without a word that it is of no special sort, as pages do.
const NAME_OF_SORT: &str = "AXRoleDescription";
/// What an empty field says in place of a name. Left out of a question about a whole window: the few fields without a name
/// are asked by themselves.
const HINT: &str = "AXPlaceholderValue";
const TEXT: &str = "AXStaticText";
/// Its name and what describes it.
const TITLE: std::ops::Range<usize> = 2..4;
const VALUE: usize = 5;
const ADDRESS: usize = 9;
const LOADED: usize = 10;
const LABEL: usize = 11;

/// The questions about one thing.
pub(crate) struct Questions {
    /// For something asked by itself, and for what is in a row. SwiftUI makes what is out of view anew for each
    /// question, so there is no asking it for more afterwards.
    pub(crate) all: Names,
    /// For a whole window in one question: as little as will do, without the name of its sort and with it.
    window: [Names; 2],
}

impl Questions {
    pub(crate) fn new() -> Questions {
        let names = |more: &[&'static str]| Names::new(&[&FACTS[..], more].concat());
        Questions { all: names(&[NAME_OF_SORT, HINT]), window: [names(&[]), names(&[NAME_OF_SORT])] }
    }
}

/// Asks the real app, until then.
pub(crate) struct Asking<'a> {
    pub(crate) questions: &'a Questions,
    pub(crate) rows: &'a Names,
    pub(crate) sorts: &'a RefCell<Sorts>,
    pub(crate) until: Moment,
    /// What was told ahead of being asked.
    pub(crate) ahead: RefCell<HashMap<El, Facts<El>>>,
    /// A window asked about before it was known to be there still.
    pub(crate) early: RefCell<Option<Early>>,
    /// The texts read so far in this window, and what they say. Never from an earlier read.
    pub(crate) texts: RefCell<HashMap<El, String>>,
}

/// The answer about all of a window, on its way in a thread of its own. The app gets that question together with the
/// first and needn't wait for us in between.
pub(crate) struct Early {
    of: El,
    told: Receiver<Whole>,
}

impl Early {
    pub(crate) fn ask(of: El, questions: &Arc<Questions>, sorts: &Sorts, until: Moment) -> Early {
        let (tell, told) = channel();
        let (its, questions, which) = (of.clone(), Arc::clone(questions), usize::from(sorts.left_out));
        std::thread::spawn(move || {
            let whole = its.ask_whole(&questions.window[which], until);
            clock::trace_read(|| "told all at once".to_owned());
            drop(tell.send(whole));
        });
        Early { of, told }
    }
}

/// These may hold a secret.
pub(crate) const FIELDS: [&str; 3] = ["AXTextField", "AXTextArea", "AXComboBox"];

/// These too are named by what stands beside them. A row or a link is called by the words in it, and so is a button.
const LABELLED: [&str; 7] = [
    "AXPopUpButton",
    "AXMenuButton",
    "AXCheckBox",
    "AXRadioButton",
    "AXSlider",
    "AXIncrementor",
    "AXColorWell",
];

pub(crate) const SECRET: &str = "AXSecureTextField";

/// Makes sense of the answers to [`FACTS`].
pub(crate) fn facts(all: &[Value]) -> Option<Facts<El>> {
    let [role, subrole, names @ .., value, enabled, selected, children, address, loaded, _, mark] =
        all.get(..FACTS.len())?
    else {
        return None;
    };
    Some(Facts {
        role: role.text(),
        subrole: subrole.text(),
        label: names.iter().map(Value::text).find(|n| !n.is_empty()).unwrap_or_default(),
        value: value.text(),
        address: address.text(),
        begins: mark.mark(),
        disabled: enabled.flag() == Some(false),
        selected: selected.flag() == Some(true),
        loading: loaded.unclear() || loaded.flag() == Some(false),
        unclear: role.unclear() || subrole.unclear(),
        unread: Unread {
            // A worse name than the one it couldn't tell would be taken for it.
            name: names.iter().take_while(|n| n.text().is_empty()).any(Value::unclear),
            value: value.unclear(),
            inside: children.unclear(),
            address: address.unclear(),
        },
        children: children.elements(),
    })
}

/// Whether it says that it has no title. Then the text that it says is its name is one, even if it can't tell what
/// describes it, as a switch in SwiftUI's forms can't (run 52225769331). A title that it couldn't tell may be another.
fn untitled(all: &[Value]) -> bool {
    all.get(TITLE.start).is_some_and(|title| title.text().is_empty() && !title.unclear())
}

/// Whether it left out, without a word, what counts for this one: the words of something that has none otherwise, the
/// address of a page or a link, or whether a page is there whole. It may have none, or it couldn't tell. Asked by itself, it says which.
fn silent(all: &[Value], about: &Facts<El>) -> bool {
    let missing = |range: std::ops::Range<usize>| all.get(range).is_none_or(|v| v.iter().any(Value::missing));
    let speaks = matches!(about.role.as_str(), TEXT | "AXHeading");
    let wordless = speaks && about.label.is_empty() && about.value.is_empty();
    wordless && missing(TITLE.start..VALUE + 1)
        || matches!(about.role.as_str(), "AXWebArea" | "AXLink") && missing(ADDRESS..ADDRESS + 1)
        || about.role == "AXWebArea" && missing(LOADED..LOADED + 1)
}

/// What an app calls its fields, in the language it speaks, and whether every one of that name was plain.
#[derive(Default)]
pub(crate) struct Sorts {
    plain: HashMap<String, bool>,
    /// Whether anything here left its sort out, so that the names are worth asking for.
    pub(crate) left_out: bool,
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
        facts(all).filter(|f| !f.role.is_empty() && !silent(all, f) && (!Sorts::left_out(all) || named()))
    }

    /// Whether this is a field that says nothing of its sort, not even that it has none.
    fn left_out(all: &[Value]) -> bool {
        let field = all.first().is_some_and(|role| FIELDS.contains(&role.text().as_str()));
        field && all.get(1).is_none_or(Value::missing)
    }
}

impl Asking<'_> {
    /// Adds the name of something that has none: the text that it says is its name, or what an empty field says in its place. If
    /// that text couldn't be told, nothing stands in for it, but in rows asked for at once: SwiftUI makes those anew each time.
    fn whole(&self, el: &El, all: &[Value], mut about: Facts<El>) -> Result<Facts<El>, Lost> {
        let named = all.get(TITLE).is_some_and(|t| t.iter().any(|t| !t.text().is_empty()));
        let field = FIELDS.contains(&about.role.as_str());
        let (label, hint) = (&all[LABEL], all.get(FACTS.len() + 1));
        if named || !field && !LABELLED.contains(&about.role.as_str()) {
            return Ok(about);
        }
        // A whole window leaves out without a word what isn't there or couldn't be told. By itself, it says which.
        if hint.is_none() && label.missing() && (field || !about.label.is_empty()) {
            return Err(Lost::Unclear);
        }
        let name = match label.element() {
            None => (!label.unclear()).then(String::new),
            Some(text) => match self.texts.borrow().get(&text) {
                Some(words) => Some(words.clone()),
                None => words(
                    || text.get("AXRole", self.until).map(|role| role.text()),
                    || {
                        let role = |el: &El| el.get("AXRole", self.until).map(|role| role.text());
                        let [one, other] = [&text, el];
                        together([one, other].map(|el| window(el, self.until)), |n| {
                            sheet([one, other][n], |el| self.parent(el), role)
                        })
                    },
                    || text.get("AXValue", self.until),
                )?,
            },
        };
        match (name, hint) {
            (None, _) => {
                clock::trace(&format!("the label of {} couldn't be read", about.role));
                about.unread.name = true;
            }
            (Some(name), _) if !name.is_empty() => {
                about.label = name;
                about.unread.name &= !untitled(all);
            }
            (_, None) if field => return Err(Lost::Unclear),
            (_, Some(hint)) if field && !hint.text().is_empty() => about.label = hint.text(),
            _ => {}
        }
        Ok(about)
    }
}

/// How far up a window or a sheet is looked for.
const LEVELS: usize = 16;

/// Whether two things are in the same window, by what each says is its own. In the system's window for saving neither tells one
/// (run 52471467890): then by what each is in. If only one of them tells, it isn't known.
fn together<W: PartialEq>(
    told: [Result<W, Lost>; 2],
    sheet: impl Fn(usize) -> Result<W, Lost>,
) -> Result<bool, Lost> {
    match told {
        [Err(Lost::Unclear | Lost::Nothing), Err(Lost::Unclear | Lost::Nothing)] => {
            Ok(sheet(0)? == sheet(1)?)
        }
        [one, other] => Ok(one? == other?),
    }
}

/// The first window or sheet around this. One on the way that can't tell its role could be one.
fn sheet<W>(
    el: &W,
    up: impl Fn(&W) -> Result<W, Lost>,
    role: impl Fn(&W) -> Result<String, Lost>,
) -> Result<W, Lost> {
    let mut at = up(el)?;
    for _ in 0..LEVELS {
        match role(&at)?.as_str() {
            "" => break,
            "AXWindow" | "AXSheet" => return Ok(at),
            _ => at = up(&at)?,
        }
    }
    Err(Lost::Unclear)
}

/// The window that this is in.
pub(crate) fn window(el: &El, until: Moment) -> Result<El, Lost> {
    el.get("AXWindow", until)?.element().ok_or(Lost::Unclear)
}

/// An answer, or none if it has none to give. Only without the time or the right to ask there is no going on.
fn answered<A>(said: Result<A, Lost>) -> Result<Option<A>, Lost> {
    match said {
        Err(lost @ (Lost::Late | Lost::Refused)) => Err(lost),
        said => Ok(said.ok()),
    }
}

/// What names something, by the role of what it says is its name, whether that is in the same window, and its value. None
/// if that couldn't be told, and no words if it is no text or in another window. What a password field holds isn't even
/// asked for.
fn words(
    role: impl FnOnce() -> Result<String, Lost>,
    same: impl FnOnce() -> Result<bool, Lost>,
    value: impl FnOnce() -> Result<Value, Lost>,
) -> Result<Option<String>, Lost> {
    let said = || if role()? == TEXT && same()? { Ok(Some(value())) } else { Ok(None) };
    match said() {
        // It has no words, or isn't a name.
        Ok(None | Some(Err(Lost::Nothing))) => Ok(Some(String::new())),
        Ok(Some(Ok(value))) => Ok(Some(value.text())),
        Ok(Some(Err(lost))) | Err(lost) if matches!(lost, Lost::Late | Lost::Refused) => Err(lost),
        Ok(Some(Err(_))) | Err(_) => Ok(None),
    }
}

/// What this says, if it is a text. One without words may be one that couldn't tell them.
fn text(all: &[Value]) -> Option<String> {
    let words = all.get(VALUE).filter(|_| all[0].text() == TEXT)?.text();
    (!words.is_empty()).then_some(words)
}

impl Tree for Asking<'_> {
    type El = El;

    fn facts(&self, el: &El) -> Result<Facts<El>, Lost> {
        if let Some(told) = self.ahead.borrow_mut().remove(el) {
            if matches!(told.role.as_str(), "AXWindow" | "AXSheet") {
                self.texts.borrow_mut().clear();
            }
            return Ok(told);
        }
        let all = el.ask(&self.questions.all, self.until)?;
        self.sorts.borrow_mut().learn(&all);
        let about = facts(&all).ok_or(Lost::Unclear)?;
        self.texts.borrow_mut().extend(text(&all).map(|words| (el.clone(), words)));
        self.whole(el, &all, about)
    }

    fn ahead(&self, el: &El, window: bool) {
        let early = self.early.take().filter(|early| early.of == *el);
        let early = early.and_then(|e| e.told.recv_timeout(clock::left(self.until)).ok());
        let Whole(told) = early.unwrap_or_else(|| {
            let which = &self.questions.window[usize::from(self.sorts.borrow().left_out)];
            el.ask_whole(if window { which } else { &self.questions.all }, self.until)
        });
        // One for a password is always told as one, so a name it shares with plain fields is found out here too.
        for (_, about) in told.iter().filter(|(_, about)| about.get(1).is_some_and(|sort| !sort.missing())) {
            self.sorts.borrow_mut().learn(about);
        }
        if told.iter().any(|(_, about)| Sorts::left_out(about)) {
            self.sorts.borrow_mut().left_out = true;
        }
        self.texts.replace(told.iter().filter_map(|(el, about)| Some((el.clone(), text(about)?))).collect());
        let (all, mut sure, mut again) = (told.len(), HashMap::new(), Vec::new());
        for (el, about) in told {
            let sure_of = self.sorts.borrow().sure(&about);
            if let Some(about) = sure_of.and_then(|f| self.whole(&el, &about, f).ok()) {
                sure.insert(el, about);
            } else {
                again.push(about.first().map(Value::text).unwrap_or_default());
            }
        }
        // Their roles only: a trace holds nothing that a window says.
        again.dedup();
        clock::trace_read(|| {
            format!("{all} things told at once, {} to be asked again: {again:?}", all - sure.len())
        });
        self.ahead.borrow_mut().extend(sure);
    }

    fn place(&self, row: &El) -> Option<usize> {
        row.get("AXIndex", self.until).ok()?.text().parse().ok()
    }

    fn begins(&self, el: &El) -> Result<Vec<u8>, Lost> {
        answered(el.get(MARK, self.until)).map(|mark| mark.map(|m| m.mark()).unwrap_or_default())
    }

    fn is_webkit(&self, page: &El) -> Result<bool, Lost> {
        match page.get(WEBKIT, self.until) {
            Err(Lost::Nothing) => Ok(false),
            // One that couldn't say is taken for the sort that hides more.
            said => answered(said).map(|_| true),
        }
    }

    fn is_page(&self, group: &El) -> Result<Option<bool>, Lost> {
        let names = answered(group.names(self.until))?.filter(|names| !names.is_empty());
        Ok(names.map(|names| !names.iter().any(|name| name == ELEMENTS)))
    }

    fn parent(&self, el: &El) -> Result<El, Lost> {
        el.get("AXParent", self.until)?.element().ok_or(Lost::Nothing)
    }

    fn rows(&self, el: &El) -> Result<Rows<El>, Lost> {
        let both = el.ask(self.rows, self.until)?;
        let [all, view] = &both[..] else { return Err(Lost::Unclear) };
        let rows = Rows { all: all.elements(), in_view: view.elements() };
        clock::trace_read(|| {
            format!("a table: {} rows, {} of them in view", rows.all.len(), rows.in_view.len())
        });
        Ok(rows)
    }
}

#[cfg(test)]
#[path = "../tests/unit/asking.rs"]
mod tests;
