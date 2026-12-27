//! Finds the entries of the word lists in a name. A longer entry says more than one inside it, so
//! "cancel order" counts and the "order" in it doesn't; and "sort order" is harmless as a whole.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use crate::looks::{AROUND, HARMLESS, HARMLESS_UNSPACED};
use crate::more::{MORE, MORE_UNSPACED};
use crate::risk::Risk;
use crate::words::{SPACED, UNSPACED};

/// The entries of a list.
pub(crate) fn entries(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.split(',').map(str::trim).filter(|e| !e.is_empty())
}

/// Where in a name an entry has to be.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum At {
    Anywhere,
    /// With nothing else in the name.
    Alone,
    First,
    Last,
}

struct Entry {
    words: &'static str,
    at: At,
    /// Nothing for a phrase that is harmless as a whole.
    risk: Option<Risk>,
}

/// An entry that was found, and where: from the start of its first word to the end of its last.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Hit {
    risk: Option<Risk>,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

pub(crate) struct Lexicon {
    /// By an entry's first word.
    whole: HashMap<&'static str, Vec<Entry>>,
    stems: Vec<(Risk, &'static str)>,
    /// In languages without spaces.
    inside: Vec<Entry>,
}

type List = &'static [(Risk, &'static str)];

/// For a control's name.
pub(crate) static NAMES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SPACED, MORE], true));
/// For what a window says around it.
pub(crate) static WINDOWS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SPACED, MORE, AROUND], true));
/// For what it says around a button nobody has listed.
pub(crate) static WARNINGS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[AROUND], false));

/// Whether an entry's words are among these, which have one space around each.
pub(crate) fn part(words: &str, entry: &str, at: At) -> bool {
    places(words, entry, at).next().is_some()
}

fn places(words: &str, entry: &str, at: At) -> impl Iterator<Item = usize> {
    let end = words.trim_end().len();
    words.match_indices(entry).map(|(i, _)| i).filter(move |&i| {
        let to = i + entry.len();
        let whole = words[..i].ends_with(' ') && words[to..].starts_with(' ');
        whole
            && match at {
                At::Anywhere => true,
                At::Alone => i == 1 && to == end,
                At::First => i == 1,
                At::Last => to == end,
            }
    })
}

impl Lexicon {
    fn new(lists: &[List], unspaced: bool) -> Lexicon {
        let mut l = Lexicon { whole: HashMap::new(), stems: Vec::new(), inside: Vec::new() };
        for (risk, list) in lists.iter().copied().flatten() {
            for entry in entries(list) {
                match entry.strip_suffix('*') {
                    Some(stem) => l.stems.push((*risk, stem)),
                    None => l.add(entry, Some(*risk)),
                }
            }
        }
        entries(HARMLESS).for_each(|e| l.add(e, None));
        if unspaced {
            let risky = UNSPACED.iter().chain(MORE_UNSPACED);
            let risky = risky.flat_map(|(risk, list)| entries(list).map(move |e| (Some(*risk), e)));
            for (risk, entry) in risky.chain(entries(HARMLESS_UNSPACED).map(|e| (None, e))) {
                let at = if entry.starts_with('=') { At::Alone } else { At::Anywhere };
                l.inside.push(Entry { words: entry.trim_start_matches('='), at, risk });
            }
        }
        l
    }

    fn add(&mut self, entry: &'static str, risk: Option<Risk>) {
        let at = match entry.as_bytes()[0] {
            b'=' => At::Alone,
            b'^' => At::First,
            b'$' => At::Last,
            _ => At::Anywhere,
        };
        let words = entry.trim_start_matches(['=', '^', '$']);
        self.whole.entry(words.split(' ').next().unwrap_or(words)).or_default().push(Entry {
            words,
            at,
            risk,
        });
    }

    /// Everything in these words that speaks of a risk, in the order it stands there.
    pub(crate) fn find(&self, words: &str) -> Vec<(Risk, Hit)> {
        let mut hits: Vec<Hit> = Vec::new();
        let different: BTreeSet<&str> = words.split_whitespace().collect();
        for word in different {
            for e in self.whole.get(word).into_iter().flatten() {
                let hit = |from| Hit { risk: e.risk, from, to: from + e.words.len() };
                hits.extend(places(words, e.words, e.at).map(hit));
            }
        }
        for (risk, stem) in &self.stems {
            for (from, _) in words.match_indices(stem).filter(|(i, _)| words[..*i].ends_with(' ')) {
                let to = words[from..].find(' ').map_or(words.len(), |n| from + n);
                hits.push(Hit { risk: Some(*risk), from, to });
            }
        }
        for e in &self.inside {
            let alone = |from: usize| words.trim() == e.words && from == 1;
            let found = words.match_indices(e.words).filter(|(i, _)| e.at != At::Alone || alone(*i));
            hits.extend(found.map(|(from, _)| Hit { risk: e.risk, from, to: from + e.words.len() }));
        }
        hits.sort_by_key(|h| (h.from, Reverse(h.to)));
        hits.dedup();
        // In this order, a hit lies in a longer one if any before it, of another extent, ends no sooner.
        let mut found = Vec::new();
        let mut reach = 0;
        for same in hits.chunk_by(|a, b| (a.from, a.to) == (b.from, b.to)) {
            if same[0].to > reach {
                reach = same[0].to;
                found.extend(same.iter().filter_map(|h| Some((h.risk?, *h))));
            }
        }
        found
    }

    /// Whether an entry of several words begins a name: "go to checkout" is one, whatever "go to" is.
    pub(crate) fn begins(&self, words: &str) -> bool {
        self.find(words).iter().any(|(_, h)| h.from == 1 && words[h.from..h.to].contains(' '))
    }

    /// The first risk whose entry is spelled out somewhere in here.
    pub(crate) fn spelled(&self, letters: &str) -> Option<Risk> {
        let all = self.whole.values().flatten().filter(|e| e.words.chars().count() > 2);
        all.filter(|e| letters.contains(e.words)).find_map(|e| e.risk)
    }
}
