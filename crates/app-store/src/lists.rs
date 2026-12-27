//! Apple's closed lists. A value that is in one of them can stand in a question as it is. The shape of a code proves
//! nothing: "NOTHING-IS-SENT" is capitals and hyphens too.

/// The languages of the store, from "Managing metadata in your app by using locale shortcodes", December 2026.
pub const LANGUAGES: [&str; 50] = [
    "ar-SA", "bn-BD", "ca", "cs", "da", "de-DE", "el", "en-AU", "en-CA", "en-GB", "en-US", "es-ES", "es-MX",
    "fi", "fr-CA", "fr-FR", "gu-IN", "he", "hi", "hr", "hu", "id", "it", "ja", "kn-IN", "ko", "ml-IN",
    "mr-IN", "ms", "nl-NL", "no", "or-IN", "pa-IN", "pl", "pt-BR", "pt-PT", "ro", "ru", "sk", "sl-SI", "sv",
    "ta-IN", "te-IN", "th", "tr", "uk", "ur-PK", "vi", "zh-Hans", "zh-Hant",
];

/// How often something is in the app.
pub const OFTEN: [&str; 3] = ["NONE", "INFREQUENT", "FREQUENT"];
/// What Apple still shows for answers that were given before these three.
const OFTEN_BEFORE: [&str; 2] = ["INFREQUENT_OR_MILD", "FREQUENT_OR_INTENSE"];

/// Questions about age that not every app has, so they are asked about only when Apple has an answer. Each with its
/// answers, and without any if it takes an address.
pub const AGE_EXTRA: [(&str, &[&str]); 4] = [
    ("kidsAgeBand", &["FIVE_AND_UNDER", "SIX_TO_EIGHT", "NINE_TO_ELEVEN"]),
    (
        "ageRatingOverrideV2",
        &["NONE", "NINE_PLUS", "THIRTEEN_PLUS", "SIXTEEN_PLUS", "EIGHTEEN_PLUS", "UNRATED"],
    ),
    ("koreaAgeRatingOverride", &["NONE", "ALL", "TWELVE_PLUS", "FIFTEEN_PLUS", "NINETEEN_PLUS"]),
    ("developerAgeRatingInfoUrl", &[]),
];

/// How a version goes out.
pub const RELEASES: [&str; 3] = ["MANUAL", "AFTER_APPROVAL", "SCHEDULED"];

/// Whether this is an answer about age or a way to go out, by Apple's name.
pub(crate) fn listed(value: &str) -> bool {
    let extra = || AGE_EXTRA.iter().flat_map(|(_, all)| all.iter());
    OFTEN.iter().chain(&OFTEN_BEFORE).chain(&RELEASES).chain(extra()).any(|v| *v == value)
}
