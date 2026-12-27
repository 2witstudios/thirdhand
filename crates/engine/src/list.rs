//! Lists of words and phrases, each written as one text and looked up by an index.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// The entries of a list as it is written, with commas between them.
pub(crate) fn entries(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.split(',').map(str::trim).filter(|e| !e.is_empty())
}

/// Where each word begins, in words that have one space before, between and after them.
pub(crate) fn starts(words: &str) -> impl Iterator<Item = usize> {
    words.match_indices(' ').map(|(i, _)| i + 1).filter(|&i| i < words.len())
}

/// The word that this begins with.
pub(crate) fn first(words: &str) -> &str {
    words.split(' ').next().unwrap_or(words)
}

pub(crate) struct List {
    text: &'static str,
    index: OnceLock<Index>,
}

struct Index {
    whole: HashSet<&'static str>,
    by_first: HashMap<&'static str, Vec<&'static str>>,
}

impl List {
    pub(crate) const fn new(text: &'static str) -> List {
        List { text, index: OnceLock::new() }
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = &'static str> {
        entries(self.text)
    }

    fn index(&self) -> &Index {
        self.index.get_or_init(|| {
            let mut by_first: HashMap<_, Vec<_>> = HashMap::new();
            self.entries().for_each(|e| by_first.entry(first(e)).or_default().push(e));
            Index { whole: self.entries().collect(), by_first }
        })
    }

    /// Whether it has this entry.
    pub(crate) fn contains(&self, entry: &str) -> bool {
        self.index().whole.contains(entry)
    }

    /// The entries that these words begin with, as whole words.
    pub(crate) fn begin(&self, words: &str) -> impl Iterator<Item = &'static str> {
        let some = self.index().by_first.get(first(words)).map_or(&[][..], Vec::as_slice);
        some.iter().copied().filter(move |e| words.strip_prefix(e).is_some_and(|r| r.starts_with(' ')))
    }
}
