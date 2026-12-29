//! What a dialog says that only tells what is to be chosen there, or asks what somebody's details are for. Such a sentence
//! has words of sharing or sending in it and warns of nothing. Only closed forms of a whole sentence are let off, in
//! English: with any other word in it a sentence counts as it always did.

use crate::letters::{readable, spaced};
use crate::list::List;
use crate::money::amounts;
use crate::names;
use crate::says::{risks, sentence};
use crate::view::{Control, View};

/// How a sentence begins that says what to choose.
const CHOOSE: [&str; 3] = ["choose", "select", "pick"];
/// The only words that "Choose limited or full access" may have between its first and its last.
static OF_ACCESS: List =
    List::new("a, an, the, or, and, type, level, of, limited, full, read-only, custom, no");
/// Details by a name that is no deed as well: "Email" could be one.
static ADDRESSES: List = List::new("email address, e mail address");
/// Whoever gets to see something, and that they do.
static SEEN: List = List::new(
    "everyone, everybody, anyone, anybody, others, public, people, members, visible, see, sees, seen, show, shows, shown",
);
/// Whoever else has to do with it.
static THEIRS: List = List::new(
    "by, with, partner, partners, third party, third parties, company, companies, advertiser, advertisers",
);
/// Said anywhere in a dialog, each of these means that a choice counts as soon as it is made.
static SOON: List = List::new(
    "at once, as soon as, takes effect, take effect, when you choose, when you select, once you choose, once you select",
);

fn words(text: &str) -> String {
    spaced(&readable(text))
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive(['.', '?', '!'])
}

/// Whether any of these texts of a dialog warns of something.
pub(crate) fn warns(texts: &[&str]) -> bool {
    let excused = |one: &str| of_access(one) || of_details(one);
    // Somebody who is told, or gets to see it.
    let others = |one: &str| !excused(one) && sentence(one) && SEEN.has(&words(one));
    let told = texts.iter().flat_map(|t| parts(t)).any(others);
    // Nothing but an answer may stand beside such a sentence: "Is Email Address used for tracking? No".
    let asks =
        |t: &str| !told && parts(t).all(|one| excused(one) || matches!(words(one).trim(), "" | "yes" | "no"));
    let chooses = |t: &str| CHOOSE.iter().any(|w| words(t).starts_with(&format!(" {w} ")));
    let tells = |t: &str| sentence(t) && !risks(t).is_empty() || chooses(t) && words(t).contains(" access ");
    let warns = |t: &str| SOON.has(&words(t)) || !amounts(t).is_empty() || tells(t) && !asks(t);
    texts.iter().any(|t| warns(t))
}

/// "Choose limited or full access."
fn of_access(one: &str) -> bool {
    let words = words(one).replace(" read only ", " read-only ");
    let mut words: Vec<&str> = words.split_whitespace().collect();
    words.pop_if(|last| matches!(*last, "level" | "type"));
    matches!(&words[..], [first, between @ .., "access"]
        if CHOOSE.contains(first) && between.iter().all(|word| OF_ACCESS.is(word)))
}

/// "How is Email Address used?", unless the rest of it says who gets to see that, or what else is done.
fn of_details(one: &str) -> bool {
    let words = words(one);
    let after = |words: &str, any: &[&str]| any.iter().find_map(|w| Some(words.strip_prefix(w)?.to_owned()));
    let rest = || {
        let about = after(&words, &[" how is ", " how are ", " is ", " are "])?;
        let whose = after(&about, &["the ", "your ", ""])?;
        let rest = ADDRESSES.all().find_map(|detail| whose.strip_prefix(detail))?;
        after(rest, &[" used", " linked", " collected"])
    };
    let harmless = |rest: String| {
        let acts = !risks(&rest).is_empty() || names::binds(&rest);
        rest.starts_with(' ') && !acts && !SEEN.has(&rest) && !THEIRS.has(&rest)
    };
    one.trim_end().ends_with('?') && rest().is_some_and(harmless)
}

/// Whether this is one of a list of languages by their codes, which say nothing: "ja" beside "fr-FR" is no yes. All of
/// the list has to be codes, and one of the others has a country. "ja" beside "no" could be an answer.
fn language(c: &Control, view: &View) -> bool {
    let code = |label: &str| {
        let (language, country) = label.trim().split_once('-').unwrap_or((label.trim(), "XX"));
        let lower = language.len() == 2 && language.bytes().all(|b| b.is_ascii_lowercase());
        lower && country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase())
    };
    let list = || view.list(c.id).iter().filter(|o| o.role == c.role);
    list().all(|o| code(&o.label)) && list().any(|o| o.id != c.id && o.label.contains('-'))
}

/// Whether it is called like an answer to a question, "Yes" or "ja", and isn't a language.
pub(crate) fn answering(c: &Control, view: &View) -> bool {
    (names::agrees(&c.label) || names::answers(&c.label).is_some()) && !language(c, view)
}
