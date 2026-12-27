//! The App Privacy answers: which types of data the app and its partners collect, what for, whether they are linked to
//! the user and whether they are used for tracking. A legal statement by the person, which no API takes or shows.

use std::collections::{BTreeMap, BTreeSet};

use crate::asked::{Say, line};
use crate::brief::Privacy;

/// Types of data, as Apple groups them.
pub const DATA: [(&str, &[&str]); 16] = [
    (
        "Contact Info",
        &["Name", "Email Address", "Phone Number", "Physical Address", "Other User Contact Info"],
    ),
    ("Health & Fitness", &["Health", "Fitness"]),
    ("Financial Info", &["Payment Info", "Credit Info", "Other Financial Info"]),
    ("Location", &["Precise Location", "Coarse Location"]),
    ("Sensitive Info", &["Sensitive Info"]),
    ("Contacts", &["Contacts"]),
    (
        "User Content",
        &[
            "Emails or Text Messages",
            "Photos or Videos",
            "Audio Data",
            "Gameplay Content",
            "Customer Support",
            "Other User Content",
        ],
    ),
    ("Browsing History", &["Browsing History"]),
    ("Search History", &["Search History"]),
    ("Identifiers", &["User ID", "Device ID"]),
    ("Purchases", &["Purchase History"]),
    ("Usage Data", &["Product Interaction", "Advertising Data", "Other Usage Data"]),
    ("Diagnostics", &["Crash Data", "Performance Data", "Other Diagnostic Data"]),
    ("Surroundings", &["Environment Scanning"]),
    ("Body", &["Hands", "Head"]),
    ("Other Data", &["Other Data Types"]),
];
/// What data can be used for, in Apple's words.
pub const PURPOSES: [&str; 6] = [
    "Third-Party Advertising",
    "Developer’s Advertising or Marketing",
    "Analytics",
    "Product Personalization",
    "App Functionality",
    "Other Purposes",
];

/// What is said about one type of data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) purposes: BTreeSet<&'static str>,
    pub(crate) linked: bool,
    pub(crate) tracking: bool,
}

/// The whole statement. Nothing is in it means that nothing is collected.
pub(crate) type Answers = BTreeMap<&'static str, Answer>;

/// Apple's own spelling of a name, whichever apostrophe it is written with.
fn known(name: &str, all: impl Iterator<Item = &'static str>) -> Option<&'static str> {
    let plain = |s: &str| s.replace('’', "'");
    all.into_iter().find(|n| plain(n) == plain(name))
}

pub(crate) fn types() -> impl Iterator<Item = &'static str> {
    DATA.iter().flat_map(|(_, all)| all.iter().copied())
}

/// What is open or wrong in them. All of it at once.
pub(crate) fn check(privacy: &Privacy, found: &mut Vec<String>) {
    match (privacy.collects, privacy.types.is_empty()) {
        (None, _) => found
            .push("privacy.collects: do the app or its partners collect any data? true or false".to_owned()),
        (Some(true), true) => found.push(format!(
            "privacy.types: which types of data are collected? Apple's are: {}",
            types().collect::<Vec<_>>().join(", ")
        )),
        (Some(false), false) => found.push(
            "privacy.collects is false, and privacy.types says what is collected. Which is true?".to_owned(),
        ),
        _ => {}
    }
    let mut seen = BTreeSet::new();
    for (name, said) in &privacy.types {
        let place = format!("privacy.types.\"{name}\"");
        match known(name, types()) {
            None => found.push(format!(
                "{place}: Apple has no such type. There are: {}",
                types().collect::<Vec<_>>().join(", ")
            )),
            Some(name) if !seen.insert(name) => found.push(format!("{place}: it is there twice. Which?")),
            Some(_) => {}
        }
        let purposes = said.purposes.as_deref().unwrap_or_default();
        let odd = purposes.iter().any(|p| known(p, PURPOSES.into_iter()).is_none());
        if purposes.is_empty() || odd {
            found.push(format!("{place}.purposes: what is it used for? Some of: {}", PURPOSES.join(", ")));
        }
        for (part, said, asks) in [
            ("linked", said.linked, "is it linked to the user's identity"),
            ("tracking", said.tracking, "is it used for tracking"),
        ] {
            if said.is_none() {
                found.push(format!("{place}.{part}: {asks}? true or false"));
            }
        }
    }
}

/// The statement in a brief that was checked.
pub(crate) fn answers(privacy: &Privacy) -> Answers {
    let one = |(name, said): (&String, &crate::brief::Collected)| {
        let purposes = said.purposes.iter().flatten();
        let answer = Answer {
            purposes: purposes.filter_map(|p| known(p, PURPOSES.into_iter())).collect(),
            linked: said.linked?,
            tracking: said.tracking?,
        };
        Some((known(name, types())?, answer))
    };
    privacy.types.iter().filter_map(one).collect()
}

/// Each answer in words, one by one.
pub(crate) fn said(answers: &Answers) -> Vec<Say> {
    if answers.is_empty() {
        return vec![line("This app and its partners collect no data.")];
    }
    let one = |(name, a): (&&str, &Answer)| {
        let (linked, tracking) = (not(a.linked), not(a.tracking));
        let what = format!("{name}: {linked}linked to the user, {tracking}used for tracking, collected for");
        Say::List(what, a.purposes.iter().map(|p| (*p).to_owned()).collect())
    };
    answers.iter().map(one).chain([line("No other type of data is collected.")]).collect()
}

fn not(is: bool) -> &'static str {
    if is { "" } else { "not " }
}

/// What a page of App Store Connect says, from its text: a line for each type of data, as `Edit Crash Data App
/// Functionality. Not linked to the user. Not used for tracking.` The error names what couldn't be read: half an
/// answer is none.
pub(crate) fn read(page: &str) -> Result<Answers, String> {
    // Where each line begins, and of what type it is.
    let mut begins: Vec<(usize, usize, &'static str)> = Vec::new();
    for (word, set) in [("Edit ", true), ("Set Up ", false)] {
        for (at, _) in page.match_indices(word) {
            let rest = &page[at + word.len()..];
            let mut named: Vec<&str> = types().filter(|t| rest.starts_with(t)).collect();
            named.sort_by_key(|t| t.len());
            let Some(name) = named.pop() else { continue };
            if !set {
                return Err(format!("{name} isn't set up on the page"));
            }
            begins.push((at, at + word.len() + name.len(), name));
        }
    }
    begins.sort_unstable();
    // The rest of the page may say anything but an answer: Apple can add a type of data that isn't known here.
    let apart = |text: &str| {
        let text = text.to_lowercase();
        if ["linked to the user", "used for tracking"].iter().any(|shape| text.contains(shape)) {
            return Err("the page shows an answer about something that isn't known here".to_owned());
        }
        Ok(())
    };
    apart(&page[..begins.first().map_or(page.len(), |b| b.0)])?;
    let none = page.contains("Data Not Collected");
    if begins.is_empty() {
        return if none { Ok(Answers::new()) } else { Err("the page shows no answers".to_owned()) };
    }
    if none {
        return Err("the page says that no data is collected, and shows types of data".to_owned());
    }
    let mut answers = Answers::new();
    for (n, (_, from, name)) in begins.iter().enumerate() {
        let next = begins.get(n + 1).map(|b| b.0);
        let text = page[*from..next.unwrap_or(page.len())].trim();
        let (answer, rest) = one(text).ok_or_else(|| format!("the line of {name} can't be read whole"))?;
        // After the last line comes the rest of the page.
        if next.is_none() {
            apart(rest)?;
        } else if !rest.trim().is_empty() {
            return Err(format!("the line of {name} says more than the answers"));
        }
        if answers.insert(name, answer).is_some() {
            return Err(format!("{name} is on the page twice"));
        }
    }
    Ok(answers)
}

/// The answers at the beginning of a text, and what comes after.
fn one(text: &str) -> Option<(Answer, &str)> {
    let (purposes, rest) = text.split_once(". ")?;
    let purposes: Option<BTreeSet<&'static str>> =
        purposes.split(", ").map(|p| known(p, PURPOSES.into_iter())).collect();
    let after = |text: &'_ str, yes: &str, no: &str| {
        let is = text.starts_with(yes);
        (is || text.starts_with(no)).then_some((is, if is { yes.len() } else { no.len() }))
    };
    let (linked, long) = after(rest, "Linked to the user.", "Not linked to the user.")?;
    let rest = rest[long..].trim_start();
    let (tracking, long) = after(rest, "Used for tracking.", "Not used for tracking.")?;
    Some((Answer { purposes: purposes?, linked, tracking }, &rest[long..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Apple adds a type of data. Wherever its line stands, one more statement is on the page than was read.
    #[test]
    fn an_answer_about_an_unknown_type_is_never_passed_over() {
        let new = "Edit Sleep Data Analytics. Linked to the user. Used for tracking.";
        let not = "Edit Sleep Data Analytics. Not linked to the user. Not used for tracking.";
        let other = ONE.replace("Crash", "Performance");
        for new in
            [new, not, "Edit Sleep Data Analytics. Linked to the user.", "Sleep Data. Used for tracking"]
        {
            for page in [
                format!("App Privacy {new} {ONE} Help"),
                format!("App Privacy {ONE} {new} Help"),
                format!("App Privacy {ONE} {new} {other} Help"),
                format!("App Privacy {new} Help"),
                format!("App Privacy Data Not Collected {new} Help"),
            ] {
                assert!(read(&page).is_err(), "{page}");
            }
        }
        let page = format!(
            "Data Types {ONE} {other} Data Used to Track You Data Linked to You Data Not Linked to You"
        );
        assert_eq!(read(&page).unwrap().len(), 2);
    }

    const ONE: &str =
        "Edit Crash Data App Functionality, Analytics. Not linked to the user. Not used for tracking.";

    #[test]
    fn a_page_is_read_whole_or_not_at_all() {
        let answers = read(&format!("App Privacy {ONE} Help")).unwrap();
        let crash = &answers["Crash Data"];
        assert_eq!((crash.purposes.len(), crash.linked, crash.tracking), (2, false, false));
        assert!(read("Data Not Collected Edit").unwrap().is_empty());
        for (page, why) in [
            (String::new(), "no answers"),
            (format!("{ONE} Set Up Name"), "Name isn't set up"),
            (format!("{ONE} {ONE}"), "twice"),
            (format!("Data Not Collected {ONE}"), "no data is collected, and shows"),
            (format!("{ONE} It is sold. {}", ONE.replace("Crash", "Performance")), "says more"),
            (ONE.replace("Analytics", "Something New"), "Crash Data can't be read"),
            (ONE.replace(" Not used for tracking.", "…"), "Crash Data can't be read"),
        ] {
            let error = read(&page).unwrap_err();
            assert!(error.contains(why), "{page}: {error}");
        }
    }
}
