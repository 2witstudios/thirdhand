//! Where a key landed in a browser's page, by what the page itself shows then: see [`engine::landing`]. Windows says of no key which control
//! took it. No text leaves here: the events have the key's ticket alone, and nothing is traced.

use std::sync::Mutex;

use engine::chord::Chord;
use engine::hands::{Answer, Ticket, What};
use engine::landing::{Field, Unseen};
use engine::place::Place;
use engine::view::{Control, Role};
use windows::Win32::UI::Accessibility::*;

use crate::read::Key;
use crate::session::Session;
use crate::{ears, lock, quirks, uia};

/// A longer text isn't read on: the front is lent meanwhile. In the units that Windows counts texts in.
const LONGEST: i32 = 20_000;
/// With more controls than this no password field is looked for, and so nothing is said.
const MOST: usize = 2_000;

/// The keys that went into each page and weren't seen to land. Without a page: into one that couldn't be told.
static PAGES: Mutex<Vec<(u32, Option<Key>, Unseen)>> = Mutex::new(Vec::new());

fn value(field: &uia::Element) -> Option<String> {
    let value = field.can::<IUIAutomationValuePattern>(UIA_ValuePatternId)?;
    // SAFETY: an ordinary call.
    unsafe { value.CurrentValue() }.ok().map(|v| v.to_string())
}

/// Where the cursor is in a value, by the browser's own text of the field. That can lack line breaks at the end, and only those: which of them
/// the cursor is behind isn't told then. The value itself is never cut.
fn placed(value: &str, all: &str, before: &str, picked: &str) -> Option<Field> {
    let breaks = |c| c == '\n';
    let rest = value.strip_prefix(before)?.strip_prefix(picked)?;
    if all.trim_end_matches(breaks) != value.trim_end_matches(breaks) {
        return None;
    }
    let ends = if all != value && picked.is_empty() && rest.chars().all(breaks) { rest.len() } else { 0 };
    let from = before.chars().count();
    Some(Field { text: value.into(), from, to: from + picked.chars().count(), ends })
}

fn field(element: &uia::Element) -> Option<Field> {
    let api = element.can::<IUIAutomationTextPattern>(UIA_TextPatternId)?;
    // SAFETY: ordinary calls on ranges of our own.
    let (all, before, picked) = unsafe {
        let all = api.DocumentRange().ok()?;
        let picked = api.GetSelection().and_then(|s| s.GetElement(0));
        let words = all.GetText(LONGEST + 1).ok()?;
        if words.len() > LONGEST as usize {
            return None;
        }
        let words = words.to_string();
        let text = value(element)?;
        // An empty field has one place for the cursor. Its text can be another than its value: a hint, or a line's end.
        if text.is_empty() {
            return Some(Field { text, from: 0, to: 0, ends: 0 });
        }
        let (picked, before) = (picked.ok()?, all.Clone().ok()?);
        let (end, start) = (TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start);
        before.MoveEndpointByRange(end, &picked, start).ok()?;
        ((words, text), before.GetText(-1).ok()?.to_string(), picked.GetText(-1).ok()?.to_string())
    };
    placed(&all.1, &all.0, &before, &picked)
}

/// A password field, and how long what is in it is, if it says. What it is isn't kept.
type Secret = (uia::Element, Option<usize>);

fn length(secret: &uia::Element) -> Option<usize> {
    value(secret).map(|v| v.chars().count())
}

/// The password fields of this window. Nothing if that can't be told.
fn secrets(window: isize) -> Option<Vec<Secret>> {
    let top = uia::window(window, true).ok()?;
    let api = &uia::uia().ok()?.api;
    // SAFETY: ordinary calls.
    unsafe {
        let hides = api.CreatePropertyCondition(UIA_IsPasswordPropertyId, &true.into()).ok()?;
        let all = top.ask(|e| e.FindAll(TreeScope_Subtree, &hides)).ok()?;
        let found = (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()).map(uia::Element::from);
        Some(found.map(|s| (length(&s), s)).map(|(n, s)| (s, n)).collect())
    }
}

/// What there was just before a key went into a page.
pub(crate) struct Before {
    page: Option<Key>,
    key: Chord,
    window: isize,
    field: uia::Element,
    /// Each text that this key can give there, and how many characters it replaces.
    gives: Vec<String>,
    replaces: usize,
    secrets: Vec<Secret>,
}

/// The page around all the others that this is in.
fn page(s: &Session, control: &Control) -> Option<Key> {
    let Place::Page(mut around) = control.place.clone() else { return None };
    while let Some(within) = around.within.clone() {
        around = within;
    }
    let outermost = Place::Page(around);
    let pages = s.nodes.values().filter(|n| n.control.role == Role::Page && n.control.place == outermost);
    pages.map(|n| n.key.clone()).min()
}

/// Read before the cursor is asked for the last time, so that nothing comes between that and the key. Nothing if it is judged for no page.
pub(crate) fn before(s: &Session, at: Option<&Control>, window: isize, key: &Chord) -> Option<Before> {
    let at = at.filter(|c| c.in_page())?;
    let (page, node) = (page(s, at), s.nodes.get(&at.id)?);
    let (puts, few) = (key.puts(), s.nodes.len() <= MOST);
    let secrets = if puts && few { secrets(window) } else { None };
    let told = secrets.as_ref().is_some_and(|all| all.iter().all(|s| s.1.is_some()));
    let gives = if told && at.role.writes() { field(&node.element) } else { None };
    Some(Before {
        page,
        key: key.clone(),
        window,
        field: node.element.clone(),
        gives: gives.as_ref().map(|f| f.after(key)).unwrap_or_default(),
        replaces: gives.map_or(0, |f| f.to - f.from),
        secrets: secrets.unwrap_or_default(),
    })
}

impl Before {
    /// The key went. Looks what comes of it, on a thread of its own: neither the front nor the call waits for that.
    pub(crate) fn went(self, pid: u32, ticket: Ticket) -> Answer {
        {
            let mut pages = lock(&PAGES);
            let known = pages.iter().position(|(of, page, _)| *of == pid && *page == self.page);
            let known = known.unwrap_or_else(|| {
                pages.push((pid, self.page.clone(), Unseen::default()));
                pages.len() - 1
            });
            pages[known].2.goes(&self.key);
        }
        if self.gives.is_empty() && self.secrets.is_empty() {
            return Answer::Told;
        }
        drop(std::thread::spawn(move || {
            let mut said = None;
            ears::until(pid, quirks::LANDS, || {
                said = self.shows(pid);
                said.is_some()
            });
            match said {
                Some(Shows::InPassword) => ears::tell(pid, What::InPassword(ticket)),
                Some(Shows::Here) => ears::tell(pid, What::Landed(ticket)),
                Some(Shows::Unsure) | None => {}
            }
        }));
        Answer::Promised
    }

    fn grew(&self) -> bool {
        self.secrets.iter().any(|(s, was)| was.is_some() && length(s) != *was)
    }

    fn shows(&self, pid: u32) -> Option<Shows> {
        if self.grew() {
            return Some(Shows::InPassword);
        }
        value(&self.field).filter(|now| self.gives.contains(now))?;
        // What the page did to both came at once, perhaps between the two questions. And a password field that came since could have it.
        if self.grew() {
            return Some(Shows::InPassword);
        }
        let same = secrets(self.window).is_some_and(|now| now.len() == self.secrets.len());
        let mut pages = lock(&PAGES);
        let untold = pages.iter().any(|(of, page, _)| *of == pid && page.is_none());
        let its = pages.iter_mut().find(|(of, page, _)| *of == pid && *page == self.page);
        let here =
            same && !untold && its.is_some_and(|(_, _, unseen)| unseen.landed(&self.key, self.replaces));
        Some(if here { Shows::Here } else { Shows::Unsure })
    }
}

enum Shows {
    Here,
    InPassword,
    /// It shows that text, and another key can have given it.
    Unsure,
}

#[cfg(test)]
#[path = "../tests/unit/landed.rs"]
mod tests;
