//! All that goes to App Review with a version, also what the brief leaves alone, and what the person is asked about it:
//! their yes is for what was there then.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::look::{Ready, SLOTS, id};
use crate::person;
use crate::stand::{Stand, state};
use crate::trouble::Trouble;

/// Apple changes these itself while a version is submitted.
const MOVES: [&str; 3] = ["appStoreState", "appVersionState", "state"];

/// What Apple has.
pub(crate) struct Whole {
    /// All of it, to compare. It can hold the demo account, so it is never shown.
    pub(crate) text: String,
    /// What the app is called on the store.
    pub(crate) names: BTreeSet<String>,
    /// Whether the update goes to a growing share of people.
    pub(crate) phased: bool,
}

/// Reads all of it.
pub(crate) fn whole(apple: &Apple<'_>, app: &Value, version: &Value) -> Result<Whole, Trouble> {
    let (mut all, mut names) = (vec![plain(version)], BTreeSet::new());
    let path = format!("/v1/appStoreVersions/{}", id(version));
    for words in apple.list(&format!("{path}/appStoreVersionLocalizations"))? {
        all.push(plain(&words));
        for (kind, one) in [("APP_SCREENSHOT", "image"), ("APP_PREVIEW", "video")] {
            let there = apple.list(&format!(
                "/v1/appStoreVersionLocalizations/{}/placements?filter[placementType]={kind}\
                 &sort=placementGroupPosition&include={one}",
                id(&words)
            ))?;
            let shown = |p: &Value| {
                let place = &p["attributes"]["placementGroup"];
                json!([kind, place, p["relationships"][one]["data"]["id"]]).to_string()
            };
            all.extend(there.iter().map(shown));
        }
    }
    all.push(plain(&apple.read(&format!("{path}/appStoreReviewDetail"))?));
    let phased = apple.read(&format!("{path}/appStoreVersionPhasedRelease"))?;
    all.push(plain(&phased));
    all.push(id(&apple.read(&format!("{path}/build"))?).to_owned());
    let infos = apple.list(&format!("/v1/apps/{}/appInfos?include={}", id(app), SLOTS.join(",")))?;
    let old = ["READY_FOR_DISTRIBUTION", "REPLACED_WITH_NEW_INFO"];
    let new = |i: &&Value| !old.iter().any(|s| i["attributes"]["state"] == *s);
    for info in infos.iter().filter(new) {
        all.push(plain(info));
        all.extend(SLOTS.iter().map(|s| info["relationships"][s]["data"]["id"].to_string()));
        for words in apple.list(&format!("/v1/appInfos/{}/appInfoLocalizations", id(info)))? {
            all.push(plain(&words));
            names.extend(words["attributes"]["name"].as_str().map(str::to_owned));
        }
        all.push(plain(&apple.read(&format!("/v1/appInfos/{}/ageRatingDeclaration", id(info)))?));
    }
    Ok(Whole { text: all.join("\n"), names, phased: !phased.is_null() })
}

fn plain(thing: &Value) -> String {
    let mut about = thing["attributes"].clone();
    if let Some(about) = about.as_object_mut() {
        about.retain(|name, _| !MOVES.contains(&name.as_str()));
    }
    about.to_string()
}

/// What the person says yes to. Texts and pictures don't fit, so it says where they can be read as Apple has them. If
/// they change after this, nothing is submitted.
pub(crate) fn question(ready: &Ready, app: &Value, stand: &Stand, all: &Whole) -> Vec<String> {
    let (brief, mut said) = (&ready.brief, Vec::new());
    // The question names the app already.
    let known = app["attributes"]["name"].as_str().unwrap_or("");
    let others: Vec<String> = all.names.iter().filter(|n| *n != known).map(|n| person::shown(n)).collect();
    if !others.is_empty() {
        let also = if all.names.contains(known) { "also " } else { "" };
        said.push(format!("On the store it is {also}called {}.", others.join(", ")));
    }
    if state(&stand.version) == "DEVELOPER_REJECTED" {
        said.push("It was submitted before and taken back.".to_owned());
    }
    if stand.again {
        said.push(
            "App Review rejected it: this starts a new review and ends the conversation about the last one."
                .to_owned(),
        );
    }
    let beside: Vec<String> = stand.beside.iter().map(|b| person::shown(b)).collect();
    if !beside.is_empty() {
        said.push(format!("With it goes: {}.", beside.join(", ")));
    }
    said.push(format!("{}.", goes_out(&stand.version)));
    said.push(reaches(all).to_owned());
    said.push(format!("Texts and pictures: {}.", person::website(app)));
    let about = format!(
        "Submit {} {} build {} for {} to App Review?",
        person::app_name(app),
        brief.release.version,
        stand.build,
        brief.app.platform
    );
    person::question(&about, &said)
}

/// What the store calls the app, in all its languages.
pub(crate) fn names(all: &Whole) -> String {
    all.names.iter().map(|n| person::shown(n)).collect::<Vec<_>>().join(", ")
}

pub(crate) fn reaches(all: &Whole) -> &'static str {
    if all.phased {
        "It is phased: to more people each day, for seven days."
    } else {
        "It goes to everyone at once."
    }
}

/// When it reaches people, as Apple has it: the brief may leave that alone.
pub(crate) fn goes_out(version: &Value) -> String {
    let about = &version["attributes"];
    let date = about["earliestReleaseDate"].as_str().map(|d| format!(", not before {d}")).unwrap_or_default();
    match about["releaseType"].as_str() {
        Some("MANUAL") => "After approval it waits until the person releases it".to_owned(),
        Some("AFTER_APPROVAL") => "It goes out as soon as it is approved".to_owned(),
        Some(other) => format!("After approval it goes out: {other}{date}"),
        None => "Apple doesn't say when it goes out".to_owned(),
    }
}
