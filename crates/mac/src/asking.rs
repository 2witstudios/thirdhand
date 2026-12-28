//! What the reader asks of a real app, and how it makes sense of the answers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use engine::hands::Moment;

use crate::ax::{El, Lost, Names, Value, Whole};
use crate::clock;
use crate::walk::{Facts, Rows, Tree, Unread};

/// Asked of everything in a window, in the order of [`facts`].
pub(crate) const FACTS: [&str; 11] = [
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
];
/// Asked after those where something left out without a word that it is of no special sort, as pages do.
const NAME_OF_SORT: &str = "AXRoleDescription";
/// What an empty field says in place of a name. Left out of a question about a whole window, where only the few fields
/// without a name are asked for it afterwards.
const HINT: &str = "AXPlaceholderValue";
/// The text beside it that it says is its name: SwiftUI names what is in a form only like this (run 52197548466). Last in
/// every question.
const LABEL: &str = "AXTitleUIElement";
static SAID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const TEXT: &str = "AXStaticText";
/// Its name and what describes it.
const TITLE: std::ops::Range<usize> = 2..4;
const VALUE: usize = 5;
const ADDRESS: usize = 9;
const LOADED: usize = 10;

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
        let way = crate::WAY.load(std::sync::atomic::Ordering::Relaxed);
        Questions {
            all: if way == 0 { names(&[NAME_OF_SORT, HINT]) } else { names(&[NAME_OF_SORT, HINT, LABEL]) },
            window: if way == 2 {
                [names(&[LABEL]), names(&[NAME_OF_SORT, LABEL])]
            } else {
                [names(&[]), names(&[NAME_OF_SORT])]
            },
        }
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
    let [role, subrole, names @ .., value, enabled, selected, children, address, loaded] =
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
    /// Adds the name of something that has none itself: the text that it says is its name, or what an empty field says
    /// in place of one. Not all are asked for these.
    fn whole(&self, el: &El, all: &[Value], mut about: Facts<El>) -> Result<Facts<El>, Lost> {
        let named = all.get(TITLE).is_some_and(|t| t.iter().any(|t| !t.text().is_empty()));
        let field = FIELDS.contains(&about.role.as_str());
        if named || !field && !LABELLED.contains(&about.role.as_str()) {
            return Ok(about);
        }
        if about.subrole == "AXSwitch" && SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 {
            let each: Vec<_> = all[2..5].iter().map(Value::code).collect();
            println!("SWITCH {each:?} link {:?} there {:?} unread {:?} of {}", all.last().map(Value::code), all.last().is_some_and(|v| v.element().is_some()), about.unread, all.len());
        }
        let way = crate::WAY.load(std::sync::atomic::Ordering::Relaxed);
        let single = all.len() == FACTS.len() + if way == 0 { 2 } else { 3 };
        if way == 0 && !field {
            return Ok(about);
        }
        let link = match way {
            0 => None,
            1 if !single => match el.get(LABEL, self.until) {
                Err(Lost::Nothing) => None,
                told => told?.element(),
            },
            _ => all.last().and_then(Value::element),
        };
        if let Some(text) = link {
            let read = self.texts.borrow().get(&text).cloned();
            about.label = read.map_or_else(|| self.words(&text, el), Ok)?;
            // A switch in a form can't say whether it has a title, and says which text is its own.
            about.unread.name &= about.label.is_empty();
        }
        if field && about.label.is_empty() {
            about.label = match all.get(FACTS.len() + 1).filter(|_| single) {
                Some(hint) => hint.text(),
                None => match el.get(HINT, self.until).map(|v| v.text()) {
                    // It has none. If it can't say, it is asked by itself for everything.
                    Err(Lost::Nothing) => String::new(),
                    hint => hint?,
                },
            };
        }
        Ok(about)
    }

    /// What this text says, if it is one and in the same window as `el`. Nothing else is a name, and what a password field
    /// holds isn't even asked for.
    fn words(&self, text: &El, el: &El) -> Result<String, Lost> {
        let said = || {
            let same = text.get("AXRole", self.until)?.text() == TEXT
                && text.get("AXWindow", self.until)?.element().ok_or(Lost::Nothing)?
                    == el.get("AXWindow", self.until)?.element().ok_or(Lost::Nothing)?;
            if same { Ok(text.get("AXValue", self.until)?.text()) } else { Err(Lost::Nothing) }
        };
        match said() {
            Err(lost @ (Lost::Late | Lost::Refused)) => Err(lost),
            said => Ok(said.unwrap_or_default()),
        }
    }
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
        if about.role == TEXT {
            self.texts.borrow_mut().insert(el.clone(), about.value.clone());
        }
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
        let texts = told.iter().filter(|(_, about)| about.first().is_some_and(|role| role.text() == TEXT));
        let texts = texts.filter_map(|(el, about)| Some((el.clone(), about.get(VALUE)?.text()))).collect();
        self.texts.replace(texts);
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

    /// What something says for each of [`FACTS`], where this names one of them. All else it has not.
    fn said(role: &str, of: &str, says: fn() -> Value) -> Vec<Value> {
        let none = || Value::why(AXError::NoValue);
        let mut all: Vec<_> = FACTS.iter().map(|name| if *name == of { says() } else { none() }).collect();
        all[0] = Value::of(Some(role));
        all
    }

    #[test]
    fn what_was_left_out_without_a_word_is_asked_again_and_what_could_not_be_told_is_known() {
        let sure = |all: &[Value]| Sorts::default().sure(all);
        for (role, of) in [("AXStaticText", "AXValue"), ("AXLink", "AXURL"), ("AXWebArea", "AXURL")] {
            assert!(sure(&said(role, of, || Value::of(None))).is_none(), "{role}");
            assert!(sure(&said(role, of, || Value::why(AXError::NoValue))).is_some(), "{role} has none");
            let refused = sure(&said(role, of, || Value::why(AXError::Failure))).unwrap().unread;
            assert_eq!((refused.value, refused.address), (of == "AXValue", of == "AXURL"));
        }
        assert!(sure(&said("AXButton", "AXURL", || Value::of(None))).is_some(), "a button has none");
        // A description doesn't stand for a title that it couldn't tell.
        let mut all = said("AXButton", "AXTitle", || Value::why(AXError::Failure));
        all[3] = Value::of(Some("blue"));
        assert!(sure(&all).unwrap().unread.name);
        all[2] = Value::of(Some("Buy"));
        assert!(!sure(&all).unwrap().unread.name);
    }
}
