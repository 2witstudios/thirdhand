//! Apple's names for things, in words that a person reads once and understands.

use serde_json::Value;

use crate::lists::{AGE_EXTRA, listed};
use crate::moment;
use crate::words::words;

/// Questions about age whose own names don't read well after "no" and "it has".
const AGES: [(&str, &str); 14] = [
    ("alcoholTobaccoOrDrugUseOrReferences", "alcohol, tobacco or drug use or references"),
    ("datingAndRelationships", "dating or relationships"),
    ("gamblingSimulated", "simulated gambling"),
    ("lootBox", "loot boxes"),
    ("messagingAndChat", "messaging or chat"),
    ("sexualContentGraphicAndNudity", "graphic sexual content or nudity"),
    ("sharedLocation", "location sharing"),
    ("socialMediaAgeRestricted", "age-restricted social media"),
    ("userGeneratedContent", "user-generated content"),
    ("violenceCartoonOrFantasy", "cartoon or fantasy violence"),
    ("violenceRealistic", "realistic violence"),
    (
        "violenceRealisticProlongedGraphicOrSadistic",
        "realistic violence that is prolonged, graphic or sadistic",
    ),
    ("ageRatingOverrideV2", "a higher rating than Apple works out"),
    ("koreaAgeRatingOverride", "another rating in Korea"),
];

/// An answer about age as a sentence. `shown` writes an answer that isn't "how often" or yes and no.
pub(crate) fn age(
    name: &str,
    want: &Value,
    until: Option<&Value>,
    shown: impl Fn(&Value) -> String,
) -> String {
    let called = AGES.iter().find(|(n, _)| *n == name).map_or_else(|| words(name), |(_, w)| (*w).to_owned());
    // These have answers of their own, and "NONE" isn't about how often.
    let own = AGE_EXTRA.iter().any(|(n, _)| *n == name);
    let often = |v: &Value| match v {
        Value::Bool(b) => Some(if *b { "yes" } else { "none" }.to_owned()),
        Value::String(s) if !own && listed(s) => Some(s.to_lowercase().replace('_', " ")),
        _ => None,
    };
    let is = match often(want).as_deref() {
        Some("none") => format!("no {called}"),
        Some("yes") => format!("it has {called}"),
        Some(how) => format!("{how} {called}"),
        None => format!("{called}: {}", shown(want)),
    };
    let was = until.map(|v| format!(", until now {}", often(v).unwrap_or_else(|| shown(v))));
    format!("Age rating: {is}{}.", was.unwrap_or_default())
}

/// `IOS` as Apple writes it for people.
pub(crate) fn platform(name: &str) -> &str {
    match name {
        "IOS" => "iOS",
        "MAC_OS" => "macOS",
        other => other,
    }
}

/// A date with its time as a person reads it, in Greenwich.
pub(crate) fn date(text: &str) -> Option<String> {
    let said = moment::said(moment::moment(text)?.try_into().ok()?);
    let month = said.get(5..7)?.parse::<usize>().ok()?.checked_sub(1)?;
    let month = "January February March April May June July August September October November December"
        .split(' ')
        .nth(month)?;
    let day = said.get(8..10)?.trim_start_matches('0');
    Some(format!("{day} {month} {}, {} UTC", said.get(..4)?, said.get(11..16)?))
}

/// How a version goes out, and how it is called when that is over.
pub(crate) fn release(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "MANUAL" => ("After approval it waits until the person releases it", "released by hand"),
        "AFTER_APPROVAL" => ("Release it by itself as soon as Apple approves it", "released once approved"),
        "SCHEDULED" => (
            "Release it by itself on its date, or once Apple approves it if that is later",
            "released on a date",
        ),
        _ => return None,
    })
}

/// A place, such as `de-DE screenshots IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE`: what one thing in it is, and its name.
pub(crate) fn place(what: &str) -> (&'static str, String) {
    let mut parts = what.splitn(3, ' ');
    let (Some(code), Some(kind), Some(slot)) = (parts.next(), parts.next(), parts.next()) else {
        return ("picture", what.to_owned());
    };
    let word = |w: &str| match w {
        "IPHONE" => "iPhone".to_owned(),
        "IPAD" => "iPad".to_owned(),
        w if w == "TV" || w.bytes().any(|b| b.is_ascii_digit()) => w.to_owned(),
        w => w.to_lowercase(),
    };
    let device: Vec<String> = slot.trim_end_matches("_PROFILE").split('_').map(word).collect();
    (if kind == "previews" { "video" } else { "screenshot" }, format!("{}, {code}", device.join(" ")))
}
