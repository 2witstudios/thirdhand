//! What App Store Connect asks for a new app. Only its website makes one; afterwards the API shows it.

use crate::brief::{Brief, NewApp};
use crate::lists::LANGUAGES;

/// What App Store Connect asks for a new app.
pub(crate) fn check(brief: &Brief, new: &NewApp, found: &mut Vec<String>) {
    let name = new.name.as_deref().unwrap_or("");
    if !(2..=30).contains(&name.chars().count()) {
        found.push("new_app.name: the app's name on the store, 2 to 30 characters".to_owned());
    }
    let language = new.language.as_deref().unwrap_or("");
    let said = brief.language.get(language);
    if !LANGUAGES.contains(&language) {
        found.push("new_app.language: the primary language, by Apple's code such as en-US".to_owned());
    } else if said.is_none() && !brief.language.is_empty() {
        found.push(format!(
            "new_app.language: the brief has no texts in {language}. Which is the primary one?"
        ));
    }
    if let Some(other) = said.and_then(|l| l.name.as_ref()).filter(|n| *n != name) {
        found.push(format!("new_app.name: \"{name}\", and language.{language}.name is \"{other}\". Which?"));
    }
    let sku = new.sku.as_deref().unwrap_or("");
    if sku.is_empty() || !sku.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)) {
        found.push(
            "new_app.sku: the person's own name for the app: letters, digits, hyphens, periods and underscores. \
             It can't be changed later"
                .to_owned(),
        );
    }
    let people = new.people.as_ref().is_some_and(|p| !p.is_empty() && p.iter().all(|p| !p.is_empty()));
    match (new.access.as_deref(), people) {
        (Some("FULL"), false) | (Some("LIMITED"), true) => {}
        (Some("FULL"), true) => found.push("new_app.people: only for access = \"LIMITED\"".to_owned()),
        (Some("LIMITED"), false) => found.push("new_app.people: who may see the app?".to_owned()),
        _ => found.push("new_app.access: FULL (the whole team sees it) or LIMITED (only some)?".to_owned()),
    }
}
