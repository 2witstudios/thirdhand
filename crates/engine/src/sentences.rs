//! Whole sentences that are known, with nothing else in the text. A sentence that isn't here can say anything, whatever
//! words are in it, so only these are let off. They are what the systems and common programs say, in English.

use crate::list::List;
use crate::money::amounts;
use crate::names::file;

/// What a window says that asks whether to save before it closes. "Save" answers it, and does nothing else. `x` is a
/// document or a number.
static UNSAVED: List = List::new(
    "\
    save document, save changes, save file x, do you want to save file x, save changes to x, save changes before closing, \
    save changes to document x before closing, save changes to the document x before closing, \
    save the changes to image x before closing, do you want to save, do you want to save changes, \
    do you want to save changes to x, do you want to save your changes, do you want to save your changes to x, \
    do you want to save the changes, do you want to save the changes to x, do you want to save the changes you made, \
    do you want to save the changes you made to x, do you want to save the changes you made in the document x, \
    do you want to save the changes made to the document x, do you want to save the changes to the following x files, \
    want to save your changes, want to save your changes to x, would you like to save your changes, \
    your changes will be lost if you don't save them, your changes will be lost if you don't save, \
    if you don't save your changes will be lost, if you don't save the image changes from the last minute will be lost, \
    if you don't save the image changes from the last x minutes will be lost, \
    if you don't save changes from the last x minutes will be permanently lost, \
    open documents contain unsaved changes, changes which are not saved will be permanently lost, x has unsaved changes, \
    you have unsaved changes, there are unsaved changes",
);
/// What a window says beside its question, or another of its buttons, that a no to it leaves as it is.
static AS_IT_IS: List = List::new(
    "\
    this message has no subject, this message has no subject line, this message doesn't have a subject, \
    your message has no subject, there is no subject, the subject is empty, this message has no text, \
    the destination already has a file named x, replace the file in the destination, compare info for both files, there is already a file with the same name in this location, \
    an item named x already exists in this location, a file named x already exists, x already exists, \
    this can't be undone, this cannot be undone, you can't undo this, you can't undo this action, \
    this action can't be undone, this action cannot be undone, it can't be undone, \
    this action is permanent, this will delete everything",
);
/// What it says beside a question whether to delete. Beside another, "Renew your storage plan?", it says what a no costs.
static GOES: List = List::new(
    "\
    everything in it will be deleted, all messages in it will be deleted, \
    all files in it will be deleted, it will be deleted immediately",
);

/// Whether all of this text only asks about saving what isn't saved yet.
pub(crate) fn unsaved(text: &str) -> bool {
    all_in(&UNSAVED, text)
}

/// Whether all of this text only says how something is, whatever is answered.
pub(crate) fn as_it_is(text: &str) -> bool {
    all_in(&AS_IT_IS, text)
}

/// Whether all of it only says what goes with what is deleted.
pub(crate) fn goes_too(text: &str) -> bool {
    all_in(&GOES, text)
}

fn all_in(list: &List, text: &str) -> bool {
    let bare = nameless(text);
    let mut parts = bare.split(['.', '?', '!', ':', ';', '\n']).filter(|p| !p.trim().is_empty()).peekable();
    parts.peek().is_some() && parts.all(|part| list.names(part)) && amounts(text).is_empty()
}

/// The text with `x` for each name in quotes, each file's and each number.
fn nameless(text: &str) -> String {
    let mut all = String::new();
    let mut rest = text;
    while let Some((at, quote)) = rest.char_indices().find(|(at, c)| {
        QUOTES.iter().any(|q| q.0 == *c) && !rest[..*at].ends_with(|c: char| !c.is_whitespace())
    }) {
        let inside = &rest[at + quote.len_utf8()..];
        let closes = |c: char| QUOTES.contains(&(quote, c));
        // No name goes on in the next line.
        let Some(end) = inside.lines().next().and_then(|line| line.find(closes)) else { break };
        all += &rest[..at];
        all.push('x');
        rest = inside[end..].trim_start_matches(closes);
    }
    all += rest;
    let one = |word: &str| {
        let bare = word.trim_end_matches(['?', '.', '!', ',', ':']);
        let new = bare == "Untitled";
        let number = !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit());
        let known = if new || number || file(bare) { "x" } else { bare };
        format!("{known}{}", &word[bare.len()..])
    };
    let line = |line: &str| line.split_whitespace().map(one).collect::<Vec<_>>().join(" ");
    all.lines().map(line).collect::<Vec<_>>().join("\n")
}

const QUOTES: [(char, char); 6] = [('“', '”'), ('„', '“'), ('"', '"'), ('‘', '’'), ('«', '»'), ('\'', '\'')];
