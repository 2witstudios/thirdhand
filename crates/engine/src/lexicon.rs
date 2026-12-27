//! Finds the entries of the word lists in a name. A longer entry says more than one inside it, so
//! "cancel order" counts and the "order" in it doesn't; and "sort order" is harmless as a whole.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::list::{entries, first, starts};
use crate::more::{MORE, MORE_UNSPACED};
use crate::phrases::{AROUND, HARMLESS, HARMLESS_UNSPACED};
use crate::risk::Risk;
use crate::words::{SPACED, UNSPACED};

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
    /// Beginnings of words, by their first letter.
    stems: HashMap<char, Vec<(Risk, &'static str)>>,
    /// In languages without spaces, by their first letter.
    inside: HashMap<char, Vec<Entry>>,
}

type Risky = &'static [(Risk, &'static str)];

/// For a control's name.
pub(crate) static NAMES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SPACED, MORE]));
/// For what a window says around it.
pub(crate) static WINDOWS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SPACED, MORE, AROUND]));

fn letter(words: &str) -> char {
    words.chars().next().unwrap_or(' ')
}

impl Lexicon {
    fn new(lists: &[Risky]) -> Lexicon {
        let mut l = Lexicon { whole: HashMap::new(), stems: HashMap::new(), inside: HashMap::new() };
        for (risk, list) in lists.iter().copied().flatten() {
            for entry in entries(list) {
                match entry.strip_suffix('*') {
                    Some(stem) => l.stems.entry(letter(stem)).or_default().push((*risk, stem)),
                    None => l.add(entry, Some(*risk)),
                }
            }
        }
        HARMLESS.entries().for_each(|e| l.add(e, None));
        let risky = UNSPACED.iter().chain(MORE_UNSPACED);
        let risky = risky.flat_map(|(risk, list)| entries(list).map(move |e| (Some(*risk), e)));
        for (risk, entry) in risky.chain(HARMLESS_UNSPACED.entries().map(|e| (None, e))) {
            let at = if entry.starts_with('=') { At::Alone } else { At::Anywhere };
            let words = entry.trim_start_matches('=');
            l.inside.entry(letter(words)).or_default().push(Entry { words, at, risk });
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
        self.whole.entry(first(words)).or_default().push(Entry { words, at, risk });
    }

    /// Everything in these words that speaks of a risk, in the order it stands there.
    pub(crate) fn find(&self, words: &str) -> Vec<(Risk, Hit)> {
        let mut hits: Vec<Hit> = Vec::new();
        let end = words.trim_end().len();
        for from in starts(words) {
            let here = &words[from..];
            for e in self.whole.get(first(here)).into_iter().flatten() {
                let to = from + e.words.len();
                let whole = here.strip_prefix(e.words).is_some_and(|rest| rest.starts_with(' '));
                let placed = match e.at {
                    At::Anywhere => true,
                    At::Alone => from == 1 && to == end,
                    At::First => from == 1,
                    At::Last => to == end,
                };
                if whole && placed {
                    hits.push(Hit { risk: e.risk, from, to });
                }
            }
            for (risk, _) in
                self.stems.get(&letter(here)).into_iter().flatten().filter(|s| here.starts_with(s.1))
            {
                hits.push(Hit { risk: Some(*risk), from, to: from + first(here).len() });
            }
        }
        for (from, c) in words.char_indices() {
            for e in self.inside.get(&c).into_iter().flatten().filter(|e| words[from..].starts_with(e.words))
            {
                if e.at != At::Alone || words.trim() == e.words {
                    hits.push(Hit { risk: e.risk, from, to: from + e.words.len() });
                }
            }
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
