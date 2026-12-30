//! What an app calls its fields, so that one for a password isn't taken for a plain one.

use std::collections::HashMap;

use super::{FACTS, FIELDS, SECRET, facts, silent};
use crate::ax::{El, Value};
use crate::walk::Facts;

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
    pub(super) fn learn(&mut self, all: &[Value]) {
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
    pub(super) fn sure(&self, all: &[Value]) -> Option<Facts<El>> {
        let named = || all.get(FACTS.len()).is_some_and(|name| self.plain(&name.text()));
        facts(all).filter(|f| !f.role.is_empty() && !silent(all, f) && (!Sorts::left_out(all) || named()))
    }

    /// Whether this is a field that says nothing of its sort, not even that it has none.
    pub(super) fn left_out(all: &[Value]) -> bool {
        let field = all.first().is_some_and(|role| FIELDS.contains(&role.text().as_str()));
        field && all.get(1).is_none_or(Value::missing)
    }
}
