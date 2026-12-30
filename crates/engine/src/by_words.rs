//! What something without a name of its own is called: by the words in it.

use crate::view::{Control, Role};

/// More words than this don't make a name.
const MOST: usize = 8;

/// Its name, and whether that is all they say. Only words in its very own place count: a frame's are another page's, and it may not be told
/// that they are. Nothing counts from a dialog in it on.
pub fn by_words<'c>(of: &Control, inside: impl Iterator<Item = &'c Control>) -> Option<(String, bool)> {
    let own = inside.take_while(|c| c.role != Role::Dialog).filter(|c| c.place == of.place && !c.secure);
    let words: Vec<&str> = own.map(Control::words).filter(|w| !w.is_empty()).collect();
    let name = words[..words.len().min(MOST)].join(" · ");
    (!name.is_empty()).then_some((name, words.len() <= MOST))
}
