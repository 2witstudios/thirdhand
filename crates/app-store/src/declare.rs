//! The person's yes to the App Privacy answers, and whether App Store Connect shows just those before they are
//! published. Apple's own dialog doesn't repeat them, so nobody can agree to them there.
//!
//! The page's text comes from whoever works on the website. So `declared` finds a mistake of theirs, and no lie.

use std::path::Path;

use serde_json::Value;

use crate::asked::{Asked, line};
use crate::brief::{Brief, Privacy};
use crate::kept;
use crate::person::{self, Yes};
use crate::privacy::{self, Answers};
use crate::shop;
use crate::trouble::Trouble;
use crate::words::Quotes;

/// How long a yes counts, in seconds: the person may have to sign in first.
const DAY: u64 = 24 * 60 * 60;

/// The answers, or what is open about them.
pub(crate) fn answers(brief: &Brief) -> Result<Answers, Vec<String>> {
    let mut found = Vec::new();
    crate::check::basics(brief, &mut found);
    let none = Privacy { collects: None, types: Default::default() };
    let said = brief.privacy.as_ref().unwrap_or(&none);
    privacy::check(said, &mut found);
    if found.is_empty() { Ok(privacy::answers(said)) } else { Err(found) }
}

/// Stands for exactly these answers for this app.
fn mark(brief: &Brief, answers: &Answers) -> String {
    shop::code([brief.app.bundle_id.clone(), format!("{answers:?}")].into_iter())
}

/// Asks for a yes to every answer, and remembers it. Tells Apple nothing.
pub(crate) fn declare(
    app: &Value,
    brief: &Brief,
    answers: &Answers,
    (yes, keeps, now): (Yes<'_>, Option<&Path>, u64),
    quotes: &Quotes,
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    let (about, mut said) = person::about(app, quotes, |app| {
        format!("State this about {app} at Apple, as its App Privacy answers?")
    });
    said.push(line("They are legal statements in your name, and the store shows them for all versions."));
    said.extend(privacy::said(answers));
    let asked = Asked::new(about, said);
    let ours = mark(brief, answers);
    let bundle = &brief.app.bundle_id;
    let name = app["attributes"]["name"].as_str().unwrap_or("");
    match yes {
        Yes::Person(person) => {
            // An earlier yes doesn't outlive a no.
            kept::agree(keeps, bundle, (name, ""), now)?;
            person.agrees(&asked)?;
        }
        Yes::Code(code) if code == Some(&ours) => {}
        Yes::Code(code) => {
            if code.is_some() {
                say("The code is for other answers than these.");
            }
            asked.parts().iter().for_each(|q| say(&format!("state   {q}")));
            say(&format!("code    {ours}   After the person's yes: app-store declare <brief.toml> {ours}"));
            return Ok(1);
        }
    }
    kept::agree(keeps, bundle, (name, &ours), now)?;
    say(
        "They agreed to these answers. Nothing is at Apple yet. Enter them on App Store Connect, under App Privacy, \
         and before Publish give the page's text to app-store declared. The yes counts for a day.",
    );
    Ok(0)
}

/// Compares what the page shows with what was agreed to. Tells Apple nothing.
pub(crate) fn declared(
    brief: &Brief,
    answers: &Answers,
    page: &str,
    (keeps, now): (Option<&Path>, u64),
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let agreed = kept::agreed(keeps, &brief.app.bundle_id).filter(|a| a.at <= now && now - a.at < DAY);
    let Some(agreed) = agreed.filter(|a| a.mark == mark(brief, answers)) else {
        return Err(Trouble::Person(
            "Nobody has agreed to these answers within the last day. Run app-store declare first, and publish \
             nothing before"
                .to_owned(),
        ));
    };
    let stop = |why: String| {
        Trouble::OutOfBounds(format!("{why}. Don't publish. What was agreed to is in the brief"))
    };
    let page = flat(page);
    if agreed.name.is_empty() || !page.contains(&flat(&agreed.name)) {
        return Err(stop(format!("the page doesn't name the app \"{}\"", agreed.name)));
    }
    let there = privacy::read(&page).map_err(|e| stop(format!("{e}, so it can't be compared")))?;
    let names = answers.keys().chain(there.keys().filter(|n| !answers.contains_key(*n)));
    let other: Vec<&str> = names.filter(|n| answers.get(*n) != there.get(*n)).copied().collect();
    if !other.is_empty() {
        return Err(stop(format!("the page shows other answers about {}", other.join(", "))));
    }
    // Only the whole sentence: the one for unpublished changes has other words.
    if page.contains("Your answers are published.") {
        say(&format!("Published: the page shows the {} answers that were agreed to.", answers.len()));
        return Ok(0);
    }
    say(
        "The page shows exactly what was agreed to. Not published yet: publish now, load the page again, and compare once more.",
    );
    Ok(1)
}
