//! Apple's names for things, in words that a person reads once and understands.

use serde_json::Value;

use crate::lists::AGE_EXTRA;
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
        Value::Bool(true) => Some("yes"),
        Value::Bool(false) => Some("none"),
        Value::String(s) if !own => match s.as_str() {
            "NONE" => Some("none"),
            "INFREQUENT" => Some("infrequent"),
            "INFREQUENT_OR_MILD" => Some("infrequent or mild"),
            "FREQUENT" => Some("frequent"),
            "FREQUENT_OR_INTENSE" => Some("frequent or intense"),
            _ => None,
        },
        _ => None,
    };
    let is = match often(want) {
        Some("none") => format!("no {called}"),
        Some("yes") => format!("it has {called}"),
        Some(how) => format!("{how} {called}"),
        None => format!("{called}: {}", shown(want)),
    };
    let was = until.map(|v| format!(", until now {}", often(v).map_or_else(|| shown(v), str::to_owned)));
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::check::AGE;

    #[test]
    fn answers_about_age_are_sentences() {
        let say = |name, want: Value, was: Option<Value>| age(name, &want, was.as_ref(), Value::to_string);
        assert_eq!(say("contests", json!("NONE"), None), "Age rating: no contests.");
        assert_eq!(say("messagingAndChat", json!(false), None), "Age rating: no messaging or chat.");
        assert_eq!(
            say("matureOrSuggestiveThemes", json!("INFREQUENT"), Some(json!("NONE"))),
            "Age rating: infrequent mature or suggestive themes, until now none."
        );
        assert_eq!(
            say("gambling", json!(true), Some(json!(false))),
            "Age rating: it has gambling, until now none."
        );
        // Its "NONE" is an answer of its own.
        assert_eq!(
            say("ageRatingOverrideV2", json!("NONE"), Some(json!("NINE_PLUS"))),
            "Age rating: a higher rating than Apple works out: \"NONE\", until now \"NINE_PLUS\"."
        );
    }

    /// Two questions that read the same would hide one of them.
    #[test]
    fn no_two_questions_read_the_same() {
        let names = AGE.iter().map(|(n, _)| *n).chain(AGE_EXTRA.iter().map(|(n, _)| *n));
        let mut said: Vec<String> = names.map(|n| age(n, &json!(true), None, Value::to_string)).collect();
        let all = said.len();
        said.sort();
        said.dedup();
        assert_eq!(said.len(), all);
        assert!(
            AGES.iter()
                .all(|(n, _)| AGE.iter().any(|(a, _)| a == n) || AGE_EXTRA.iter().any(|(a, _)| a == n))
        );
    }

    #[test]
    fn dates_and_places_are_for_people() {
        assert_eq!(date("2027-01-10T01:00:00-08:00").as_deref(), Some("10 January 2027, 09:00 UTC"));
        assert_eq!(date("2026-12-01T23:30:00Z").as_deref(), Some("1 December 2026, 23:30 UTC"));
        assert_eq!(date("soon"), None);
        assert_eq!(
            place("de-DE screenshots IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE"),
            ("screenshot", "iPhone dynamic island large, de-DE".to_owned())
        );
        assert_eq!(place("en-US previews IPAD_13"), ("video", "iPad 13, en-US".to_owned()));
    }
}
