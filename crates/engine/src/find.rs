//! Which control a step means, and the refs that name them.

use std::collections::{HashMap, HashSet};

use crate::receipt::{Reason, Receipt};
use crate::text::plain;
use crate::view::{Control, Id, Role, View};

/// The number each control goes by, for as long as its app runs.
#[derive(Debug, Default)]
pub(crate) struct Refs {
    known: HashMap<Id, Known>,
    last: u32,
}

#[derive(Debug)]
struct Known {
    number: u32,
    looks: Looks,
}

/// What makes a control the same to a person: its sort and its name.
type Looks = (Role, String);

fn looks(c: &Control) -> Looks {
    (c.role, c.label.clone())
}

impl Refs {
    /// Numbers what is new in a window. A control that went out of view and came back as another one
    /// gets its number back, if only one has gone and only one has come that look like it.
    pub(crate) fn learn(&mut self, view: &View) {
        let here: HashSet<Id> = view.controls.iter().map(|c| c.id).collect();
        let new: Vec<&Control> =
            view.controls.iter().filter(|c| c.role.acts() && !self.known.contains_key(&c.id)).collect();
        if new.is_empty() {
            return;
        }
        let mut gone: HashMap<&Looks, Vec<Id>> = HashMap::new();
        for (id, k) in self.known.iter().filter(|(id, _)| !here.contains(id)) {
            gone.entry(&k.looks).or_default().push(*id);
        }
        let mut alike: HashMap<Looks, u32> = HashMap::new();
        for c in view.controls.iter().filter(|c| c.role.acts()) {
            *alike.entry(looks(c)).or_default() += 1;
        }
        let back: Vec<(Id, Id)> = new
            .iter()
            .filter(|c| !c.label.is_empty() && alike.get(&looks(c)) == Some(&1))
            .filter_map(|c| match gone.get(&looks(c)).map(Vec::as_slice) {
                Some([old]) => Some((c.id, *old)),
                _ => None,
            })
            .collect();
        let order: Vec<(Id, Looks)> = new.iter().map(|c| (c.id, looks(c))).collect();
        for (id, old) in back {
            if let Some(k) = self.known.remove(&old) {
                self.known.insert(id, k);
            }
        }
        for (id, looks) in order {
            self.known.entry(id).or_insert_with(|| {
                self.last += 1;
                Known { number: self.last, looks }
            });
        }
    }

    /// Its line with its ref: `[e12] button "Save"`.
    pub(crate) fn line(&self, c: &Control) -> String {
        match self.known.get(&c.id).filter(|_| c.role.acts()) {
            Some(k) => format!("[e{}] {}", k.number, c.line()),
            None => c.line(),
        }
    }

    /// All of a window's lines.
    pub(crate) fn lines(&self, view: &View) -> Vec<String> {
        view.controls.iter().map(|c| " ".repeat(usize::from(c.depth.min(12))) + &self.line(c)).collect()
    }

    /// The control a ref or an exact label means.
    pub(crate) fn find<'v>(&self, target: &str, view: &'v View) -> Result<&'v Control, Missing> {
        let usable = || view.controls.iter().filter(|c| c.role.acts());
        if let Some(number) = target.trim().strip_prefix('e').and_then(|n| n.parse::<u32>().ok()) {
            let is = |c: &&Control| self.known.get(&c.id).is_some_and(|k| k.number == number);
            return usable().find(is).ok_or(Missing::new("It isn't in the window now.", Vec::new()));
        }
        let want = plain(target);
        let hits: Vec<&Control> = usable().filter(|c| plain(&c.label) == want).collect();
        match hits[..] {
            [one] => Ok(one),
            [] => {
                let near = usable().filter(|c| !want.is_empty() && c.label.to_lowercase().contains(&want));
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
