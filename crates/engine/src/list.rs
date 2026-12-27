//! A list of words or phrases, written as one text with commas. It is taken apart once, so that asking whether
//! something is in it costs the same however long it is: a window can have thousands of names to look at.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::letters::{readable, spaced, without_spaces};

pub(crate) struct List {
    text: &'static str,
    made: OnceLock<Made>,
}

struct Made {
    all: Vec<&'static str>,
    whole: HashSet<&'static str>,
    starts: Starts<()>,
    /// The same for those in scripts without spaces.
    unspaced: Starts<()>,
    /// How many words the longest entry has.
    most: usize,
}

/// The entries of a text with commas.
pub(crate) fn entries(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.split(',').map(str::trim).filter(|e| !e.is_empty())
}

/// Each of these once, in the order they come.
pub(crate) fn distinct<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut once = Vec::new();
    for one in all {
        if !once.contains(&one) {
            once.push(one);
        }
    }
    once
}

impl List {
    pub(crate) const fn new(text: &'static str) -> List {
        List { text, made: OnceLock::new() }
    }

    fn made(&self) -> &Made {
        self.made.get_or_init(|| {
            let all: Vec<&str> = entries(self.text).collect();
            let mut starts = Starts::default();
            let mut unspaced = Starts::default();
            all.iter().for_each(|e| starts.add(e, ()));
            all.iter().filter(|e| without_spaces(e)).for_each(|e| unspaced.add(e, ()));
            let most = all.iter().map(|e| e.split(' ').count()).max().unwrap_or(0);
            Made { whole: all.iter().copied().collect(), all, starts, unspaced, most }
        })
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = &'static str> {
        self.made().all.iter().copied()
    }

    /// Whether a label, as it is read, is one of these and nothing else.
    pub(crate) fn names(&self, label: &str) -> bool {
        self.is(&spaced(&readable(label)))
    }

    /// Whether the words are one of these, and nothing else.
    pub(crate) fn is(&self, words: &str) -> bool {
        self.made().whole.contains(words.trim())
    }

    /// Whether one of these is among the words, which have one space around each. One in a script without spaces may
    /// stand within a word.
    pub(crate) fn has(&self, words: &str) -> bool {
        let made = self.made();
        let ends = |from: usize| words[from..].match_indices(' ').map(move |(n, _)| from + n);
        words.match_indices(' ').map(|(i, _)| i + 1).any(|from| {
            ends(from).take(made.most).any(|to| to > from && made.whole.contains(&words[from..to]))
        }) || self.within(words)
    }

    /// Whether one of these that are written without spaces is anywhere in the text.
    pub(crate) fn within(&self, text: &str) -> bool {
        self.made().unspaced.find(text).next().is_some()
    }

    /// Whether one of these is anywhere in the text, be it within a word.
    pub(crate) fn holds(&self, text: &str) -> bool {
        self.made().starts.find(text).next().is_some()
    }
}

/// Things that belong to texts, found wherever one of the texts begins.
pub(crate) struct Starts<T>(HashMap<char, Vec<(&'static str, T)>>);

impl<T> Default for Starts<T> {
    fn default() -> Starts<T> {
        Starts(HashMap::new())
    }
}

impl<T> Starts<T> {
    pub(crate) fn add(&mut self, text: &'static str, thing: T) {
        if let Some(first) = text.chars().next() {
            self.0.entry(first).or_default().push((text, thing));
        }
    }

    /// Where each begins in here, and what belongs to it.
    pub(crate) fn find<'a>(&'a self, here: &'a str) -> impl Iterator<Item = (usize, &'static str, &'a T)> {
        here.char_indices().flat_map(move |(at, c)| {
            let all = self.0.get(&c).into_iter().flatten();
            all.filter(move |(text, _)| here[at..].starts_with(text)).map(move |(text, t)| (at, *text, t))
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/list.rs"]
mod tests;
