//! Finds the entries of the word lists in a name. A longer entry says more than one inside it, so
//! "cancel order" counts and the "order" in it doesn't; and "sort order" is harmless as a whole.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use crate::list::{Starts, entries};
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
    /// What a word begins with.
    stems: Starts<Risk>,
    /// In languages without spaces.
    inside: Starts<Entry>,
}

type Risky = &'static [(Risk, &'static str)];

/// For a control's name.
pub(crate) static NAMES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SPACED]));
/// For what a window says around it.
pub(crate) static WINDOWS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SPACED, AROUND]));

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
    fn new(lists: &[Risky]) -> Lexicon {
        let mut l = Lexicon { whole: HashMap::new(), stems: Starts::default(), inside: Starts::default() };
        for (risk, list) in lists.iter().copied().flatten() {
            for entry in entries(list) {
                match entry.strip_suffix('*') {
                    Some(stem) => l.stems.add(stem, *risk),
                    None => l.add(entry, Some(*risk)),
                }
            }
        }
        HARMLESS.all().for_each(|e| l.add(e, None));
        let risky = UNSPACED.iter().flat_map(|(risk, list)| entries(list).map(move |e| (Some(*risk), e)));
        for (risk, entry) in risky.chain(HARMLESS_UNSPACED.all().map(|e| (None, e))) {
            let at = if entry.starts_with('=') { At::Alone } else { At::Anywhere };
            let words = entry.trim_start_matches('=');
            l.inside.add(words, Entry { words, at, risk });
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
            hits.extend(self.again(words, word));
        }
        for (from, _, risk) in self.stems.find(words).filter(|(i, ..)| words[..*i].ends_with(' ')) {
            let to = words[from..].find(' ').map_or(words.len(), |n| from + n);
            hits.push(Hit { risk: Some(*risk), from, to });
        }
        for (from, text, e) in self.inside.find(words) {
            if e.at != At::Alone || from == 1 && words.trim() == text {
                hits.push(Hit { risk: e.risk, from, to: from + text.len() });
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

    /// The word that this one does again: "submit" for "resubmit". One with an entry of its own, as "release" has, says
    /// itself what it does.
    pub(crate) fn once<'a>(&self, word: &'a str) -> Option<&'a str> {
        word.strip_prefix("re").filter(|_| word != "return" && !self.whole.contains_key(word))
    }

    /// What it does again.
    fn again<'a>(&'a self, words: &'a str, word: &'a str) -> impl Iterator<Item = Hit> + 'a {
        let once = self.once(word).and_then(|once| self.whole.get(once));
        let entries = once.into_iter().flatten().filter(|e| e.risk.is_some());
        entries.flat_map(move |e| {
            let hit = |from| Hit { risk: e.risk, from, to: from + 2 + e.words.len() };
            places(words, word, At::Anywhere).map(hit).filter(|h| {
                let does =
                    words[h.from + 2..].strip_prefix(e.words).is_some_and(|rest| rest.starts_with(' '));
                let (first, last) = (h.from == 1, h.to == words.trim_end().len());
                does && match e.at {
                    At::Anywhere => true,
                    At::Alone => first && last,
                    At::First => first,
                    At::Last => last,
                }
            })
        })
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
