//! Which control a step means, and the refs that name them.

use std::cell::{RefCell, RefMut};
use std::collections::{HashMap, HashSet};

use crate::hands::{Action, Moment, Ticket};
use crate::held::Choices;
use crate::names::risks;
use crate::place::Place;
use crate::reach::{Cursor, cursor};
use crate::receipt::{Reason, Receipt};
use crate::table::Table;
use crate::text::{begun, harmless, plain};
use crate::view::{Control, Id, Role, View};
use crate::watch::Acted;

/// The number each control goes by, for as long as its app runs.
#[derive(Debug, Default)]
pub(crate) struct Refs {
    known: HashMap<Id, Known>,
    last: u32,
    /// The rows that were there before anything was done in the app for an agent.
    stood: HashSet<(Id, String, u8, Place)>,
    /// Whether something was.
    acted: bool,
    /// What was chosen there and still has to be committed.
    pub(crate) held: Choices,
    agent: u64,
    /// The windows in which each agent has used something, and when the read began that it was shown last.
    used: HashSet<(u64, Id)>,
    shown: HashMap<u64, Moment>,
}

#[derive(Debug)]
struct Known {
    number: u32,
    looks: Looks,
    /// What it was called when each agent was last told of it. All that nobody can tell apart count as one.
    heard: HashMap<u64, String>,
}

/// A row, as what it is called and where it stands: an app can use one again for another list. How much is in it may change.
fn row(c: &Control) -> (Id, String, u8, Place) {
    let name = c.label.trim_end_matches(|c: char| c.is_numeric() || " ()".contains(c));
    (c.id, name.to_owned(), c.depth, c.place.clone())
}

/// The number in a ref.
fn number(target: &str) -> Option<u32> {
    target.trim().strip_prefix('e')?.parse().ok()
}

/// What a control is called: a row without a name, by what is in it.
fn called(c: &Control) -> &str {
    if c.role == Role::Row && c.label.is_empty() { &c.value } else { &c.label }
}

/// A name without the count behind it: "Inbox (3)".
fn uncounted(name: &str) -> &str {
    let count = name.strip_suffix(')').and_then(|name| name.rsplit_once(" ("));
    count.filter(|(_, n)| n.parse::<u64>().is_ok()).map_or(name, |(name, _)| name)
}

const RENAMED: &str = "It is called something else than you were last told, so it wasn't used. What you were told and what it is called now are listed below. Use it again if you mean what it is now. If that changes all the time, use a control beside it, or the keyboard.";

/// What makes a control the same to a person: its sort, its name, and what stands before and after it, and
/// whose page it is on. Two buttons called "Archive" are told apart by what they stand beside.
type Looks = (Role, String, [String; 2], Place);

/// Whether it has a ref: what can be used, and a text that is too long for its line.
fn has_ref(c: &Control) -> bool {
    c.role.acts() || c.is_cut()
}

/// How everything in a window that has a ref looks.
fn looks(view: &View) -> Vec<(Id, Looks)> {
    let all = &view.controls;
    let beside = |i: Option<usize>| {
        i.and_then(|i| all.get(i)).map_or(String::new(), |c| {
            let says = if c.speaks() { &c.value } else { "" };
            format!("{} {} {says}", c.role.word(), c.label)
        })
    };
    let acts = all.iter().enumerate().filter(|(_, c)| has_ref(c));
    acts.map(|(i, c)| {
        (c.id, (c.role, c.label.clone(), [beside(i.checked_sub(1)), beside(Some(i + 1))], c.place.clone()))
    })
    .collect()
}

impl Refs {
    /// For the turn of the agent that this table is for.
    pub(crate) fn of<'r>(refs: &'r RefCell<Refs>, table: &Table) -> RefMut<'r, Refs> {
        let mut refs = refs.borrow_mut();
        refs.agent = table.agent(Ticket(0));
        refs
    }

    /// Numbers what is new in a window, of which `whole` is all there is. A control that was drawn anew gets its number back, if only one
    /// has gone and only one has come that look like it.
    pub(crate) fn learn(&mut self, view: &View, whole: &View) {
        if !self.acted {
            self.stood.extend(whole.controls.iter().filter(|c| c.role == Role::Row).map(row));
        }
        let now = looks(view);
        let here: HashSet<Id> = now.iter().map(|(id, _)| *id).collect();
        let mut gone: HashMap<&Looks, Vec<Id>> = HashMap::new();
        for (id, k) in self.known.iter().filter(|(id, _)| !here.contains(id)) {
            gone.entry(&k.looks).or_default().push(*id);
        }
        let mut alike: HashMap<&Looks, u32> = HashMap::new();
        now.iter().for_each(|(_, l)| *alike.entry(l).or_default() += 1);
        let back = |id: &Id, l: &Looks| {
            let new = !self.known.contains_key(id) && !l.1.is_empty() && alike.get(l) == Some(&1);
            match gone.get(l).filter(|_| new).map(Vec::as_slice) {
                Some([old]) => Some((*id, *old)),
                _ => None,
            }
        };
        let back: Vec<(Id, Id)> = now.iter().filter_map(|(id, l)| back(id, l)).collect();
        for (id, old) in back {
            if let Some(k) = self.known.remove(&old) {
                self.known.insert(id, k);
            }
        }
        for (id, looks) in now {
            // A page that went to another site has nothing in it that the agent has seen.
            if self.known.get(&id).is_some_and(|k| k.looks.3 != looks.3) {
                self.known.remove(&id);
            }
            let k = self.known.entry(id).or_insert_with(|| {
                self.last += 1;
                Known { number: self.last, looks: looks.clone(), heard: HashMap::new() }
            });
            // As it was last seen, which is how it would come back.
            k.looks = looks;
        }
    }

    /// Something is about to be done in the app. Whatever comes up from now on may be there because of that.
    pub(crate) fn acts(&mut self) {
        self.acted = true;
    }

    /// Whether this row was there before.
    pub(crate) fn stood(&self, c: Option<&Control>) -> bool {
        c.is_some_and(|c| self.stood.contains(&row(c)))
    }

    /// What a step calls it: its ref, or its name if it has none.
    pub(crate) fn called(&self, c: &Control) -> String {
        self.known.get(&c.id).map_or_else(|| c.label.clone(), |k| format!("e{}", k.number))
    }

    /// Its line with its ref: `[e12] button "Save"`.
    pub(crate) fn line(&self, c: &Control) -> String {
        match self.known.get(&c.id).filter(|_| has_ref(c)) {
            Some(k) => format!("[e{}] {}", k.number, c.line()),
            None => c.line(),
        }
    }

    /// All of a window's lines.
    pub(crate) fn lines(&self, view: &View) -> Vec<String> {
        view.controls.iter().map(|c| " ".repeat(usize::from(c.depth.min(12))) + &self.line(c)).collect()
    }

    /// An answer goes to the agent, and tells what a control is called if its line is in it: in the window, or after "step 1: ".
    pub(crate) fn tells(&mut self, view: &View, answer: &str) {
        self.shown.insert(self.agent, view.at);
        let start = |c: char| c.is_numeric() || " step:".contains(c);
        let lines: HashSet<&str> = answer.lines().map(|l| l.trim_start_matches(start)).collect();
        for c in &view.controls {
            let told = lines.contains(harmless(&self.line(c)).as_str());
            if let Some(k) = self.known.get_mut(&c.id).filter(|_| told) {
                k.heard.insert(self.agent, called(c).to_owned());
            }
        }
    }

    /// The agent's call begins. When the read began that it was shown last.
    pub(crate) fn began(&mut self, view: &View, whole: &View) -> Option<Moment> {
        self.learn(view, whole);
        self.shown.get(&self.agent).copied()
    }

    /// Whether this agent has used nothing yet in the window that a key would go to, or in one that it could.
    pub(crate) fn strange(&self, view: &View) -> bool {
        let on = if let Cursor::In(c) = cursor(view) { view.around(c.id) } else { &view.controls };
        let used = |c: &Control| self.used.contains(&(self.agent, c.id));
        on.is_empty() || on.iter().filter(|c| c.depth == on[0].depth).any(|c| !used(c))
    }

    /// Something was done to a control, which no key is.
    pub(crate) fn uses(&mut self, acted: Acted) -> Acted {
        let its = acted.action.control().filter(|_| !matches!(acted.action, Action::Keys(..)));
        self.held.done();
        self.used.extend(its.and_then(|c| acted.before.around(c.id).first()).map(|w| (self.agent, w.id)));
        acted
    }

    /// What the agent was told that it is called, if it may be another thing by now: nothing, if only another agent was told. A
    /// button can say what it does next. What is picked by what it says is used again for something else, as the rows of a list are.
    fn renamed(&self, c: &Control) -> Option<&str> {
        let (all, now) = (&self.known.get(&c.id)?.heard, called(c));
        let heard = all.get(&self.agent).map(String::as_str).or((!all.is_empty()).then_some(""))?;
        let picked = c.tick.is_some() || matches!(c.role, Role::Row | Role::Option | Role::Link | Role::Tab);
        let risky = || now.trim().is_empty() || [heard, now].iter().any(|name| !risks(name).is_empty());
        let other = heard != now && (picked && uncounted(heard) != uncounted(now) || risky());
        other.then_some(heard)
    }

    /// Whether this is the ref of something that may be another thing by now.
    pub(crate) fn another(&self, target: &str, view: &View) -> bool {
        number(target).and_then(|n| self.numbered(n, view)).is_some_and(|c| self.renamed(c).is_some())
    }

    /// The control with this number.
    pub(crate) fn numbered<'v>(&self, number: u32, view: &'v View) -> Option<&'v Control> {
        view.controls.iter().find(|c| self.known.get(&c.id).is_some_and(|k| k.number == number))
    }

    /// The control a ref or an exact label means.
    pub(crate) fn find<'v>(&self, target: &str, view: &'v View) -> Result<&'v Control, Missing> {
        if let Some(number) = number(target) {
            let c = self.numbered(number, view);
            let c = c.ok_or_else(|| Missing::new("It isn't in the window now.", Vec::new()))?;
            if let Some(heard) = self.renamed(c) {
                let told = if heard.is_empty() { "no name".to_owned() } else { begun(heard) };
                let seen = vec![format!("you were told {}", told), self.line(c)];
                return Err(Missing { reason: Reason::new(RENAMED).seeing(seen), may_come: false });
            }
            let text = || Missing::new("It is only a text, and nothing that can be used.", Vec::new());
            return Some(c).filter(|c| c.role.acts()).ok_or_else(text);
        }
        let hits = named(target, view);
        match hits[..] {
            [one] => Ok(one),
            [] => {
                let want = plain(target);
                let usable = view.controls.iter().filter(|c| c.role.acts());
                let near = usable.filter(|c| !want.is_empty() && c.label.to_lowercase().contains(&want));
                let near: Vec<String> = near.take(5).map(|c| self.line(c)).collect();
                let words = if near.is_empty() {
                    "No control has that label."
                } else {
                    "No control has that label. Similar ones are listed below."
                };
                Err(Missing::new(words, near))
            }
            _ => {
                let all = hits.iter().take(8).map(|c| self.line(c)).collect();
                let words = format!("{} controls have that label. Use one of the refs below.", hits.len());
                Err(Missing { reason: Reason::new(words).seeing(all), may_come: false })
            }
        }
    }
}

/// Every control that this name can mean.
pub(crate) fn named<'v>(name: &str, view: &'v View) -> Vec<&'v Control> {
    let want = plain(name);
    view.controls.iter().filter(|c| c.role.acts() && plain(&c.label) == want).collect()
}

/// Why no control was found.
#[derive(Debug)]
pub(crate) struct Missing {
    pub(crate) reason: Reason,
    /// Whether the step before may still be bringing it up.
    pub(crate) may_come: bool,
}

impl Missing {
    fn new(words: &str, near: Vec<String>) -> Missing {
        Missing { reason: Reason::new(words).seeing(near), may_come: true }
    }
}

impl From<Missing> for Receipt {
    fn from(m: Missing) -> Receipt {
        Receipt::Failed(m.reason)
    }
}

/// The option an agent means: the one with that name, or the only one with those whole words in it.
/// Part of a name never picks one that `risky` says to ask about: the agent has to say all of it.
pub(crate) fn option<'v>(
    asked: &str,
    all: &[&'v Control],
    risky: impl Fn(&str) -> bool,
) -> Option<&'v Control> {
    if let Some(exact) = all.iter().find(|o| plain(&o.label) == plain(asked)) {
        return Some(exact);
    }
    let words = |s: &str| {
        let lower = s.to_lowercase();
        let words: Vec<&str> =
            lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        format!(" {} ", words.join(" "))
    };
    let want = words(asked);
    let hits: Vec<&&Control> = all.iter().filter(|o| words(&o.label).contains(&want)).collect();
    match hits[..] {
        [one] if !want.trim().is_empty() && !risky(&one.label) => Some(one),
        _ => None,
    }
}
