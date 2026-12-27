//! Reads the brief against itself and the files it names, before anything is sent. Every gap is said at once.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::brief::{Brief, Language, PARTS, Release, Review};
use crate::moment::{full_hour, moment};
use crate::own::inside;
use crate::picture::{self, Picture};
use crate::shop;

/// Apple's questions about age. Each takes one of `OFTEN` or, where it says false, yes or no.
pub const AGE: &[(&str, bool)] = &[
    ("advertising", false),
    ("ageAssurance", false),
    ("alcoholTobaccoOrDrugUseOrReferences", true),
    ("contests", true),
    ("datingAndRelationships", false),
    ("gambling", false),
    ("gamblingSimulated", true),
    ("gunsOrOtherWeapons", true),
    ("healthOrWellnessTopics", false),
    ("horrorOrFearThemes", true),
    ("lootBox", false),
    ("matureOrSuggestiveThemes", true),
    ("medicalOrTreatmentInformation", true),
    ("messagingAndChat", false),
    ("parentalControls", false),
    ("profanityOrCrudeHumor", true),
    ("sexualContentGraphicAndNudity", true),
    ("sexualContentOrNudity", true),
    ("sharedLocation", false),
    ("socialMedia", false),
    ("socialMediaAgeRestricted", false),
    ("unrestrictedWebAccess", false),
    ("userGeneratedContent", false),
    ("violenceCartoonOrFantasy", true),
    ("violenceRealistic", true),
    ("violenceRealisticProlongedGraphicOrSadistic", true),
];
/// How often something is in the app.
pub const OFTEN: [&str; 3] = ["NONE", "INFREQUENT", "FREQUENT"];
/// Not every app has these, so they are asked about only when Apple has one.
pub(crate) const AGE_EXTRA: &[&str] =
    &["kidsAgeBand", "ageRatingOverrideV2", "koreaAgeRatingOverride", "developerAgeRatingInfoUrl"];

/// The most a text may have, and of what.
const LIMITS: &[(&str, usize, &str)] = &[
    ("name", 30, "characters"),
    ("subtitle", 30, "characters"),
    ("description", 4000, "characters"),
    ("keywords", 100, "bytes"),
    ("promotional_text", 170, "characters"),
    ("whats_new", 4000, "characters"),
];
/// Apple needs these; an empty text won't do.
const NEEDED: &[&str] =
    &["name", "description", "keywords", "support_url", "whats_new", "privacy_policy_url"];

/// A picture or video the brief names.
#[derive(Clone, Debug)]
pub struct Media {
    /// Where it is.
    pub path: PathBuf,
    /// How long it is.
    pub size: u64,
    /// What it is called at Apple, made from its content, so it can be found again.
    pub mark: String,
    /// None for a video.
    pub picture: Option<Picture>,
    /// Whether it begins as a film does.
    pub film: bool,
}

/// The files of a brief, by the name it uses.
pub type Files = BTreeMap<String, Media>;

/// Everything that is missing or wrong in the brief, or its files if nothing is. `dir` is where it lies.
pub fn check(brief: &Brief, dir: &Path) -> Result<Files, Vec<String>> {
    let mut found = Vec::new();
    for part in brief.leave.iter().filter(|p| !PARTS.contains(&p.as_str())) {
        found.push(format!("leave: there is no \"{part}\". There are: {}", PARTS.join(", ")));
    }
    basics(brief, &mut found);
    release(brief, &brief.release, &mut found);
    if brief.language.is_empty() {
        found.push("Which languages? (language.en-US and so on)".to_owned());
    }
    let mut files = Files::new();
    for (code, language) in &brief.language {
        // Apple's codes, such as en-US, ja and zh-Hans.
        let (main, rest) = code.split_once('-').unwrap_or((code, "XX"));
        let letters = |s: &str| (2..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic());
        if !letters(main) || !letters(rest) {
            found.push(format!("language.{code}: isn't one of Apple's codes, such as en-US"));
        }
        texts(brief, code, language, &mut found);
        for (part, slots) in [("screenshots", &language.screenshots), ("previews", &language.previews)] {
            media(
                brief,
                dir,
                &format!("language.{code}.{part}"),
                part,
                slots.as_ref(),
                &mut files,
                &mut found,
            );
        }
    }
    ages(brief, &mut found);
    shop::check(brief, &mut found);
    for (part, said) in [
        ("categories", brief.categories.is_some()),
        ("encryption", brief.encryption.is_some()),
        ("testflight", brief.testflight.is_some()),
        ("review", brief.review.is_some()),
    ] {
        ask(brief, part, part, said, &mut found);
    }
    let of_a_build =
        brief.encryption.is_some() || brief.testflight.as_ref().is_some_and(|t| !t.groups.is_empty());
    if brief.leaves("build") && of_a_build {
        found.push(
            "release.build: encryption and testflight are about a build. Which? Or leave them too".to_owned(),
        );
    }
    if let Some(c) = &brief.categories {
        for (part, subs) in [("primary_sub", &c.primary_sub), ("secondary_sub", &c.secondary_sub)] {
            if subs.as_ref().is_some_and(|s| s.len() > 2) {
                found.push(format!("categories.{part}: two is the most"));
            }
        }
    }
    if let Some(review) = &brief.review {
        reviewer(review, &brief.access.key_secret, &mut found);
    }
    if found.is_empty() { Ok(files) } else { Err(found) }
}

/// Which app, which key and which version: what every command needs.
pub(crate) fn basics(brief: &Brief, found: &mut Vec<String>) {
    if !["IOS", "MAC_OS"].contains(&brief.app.platform.as_str()) {
        found.push("app.platform: IOS (iPhone and iPad) or MAC_OS, one brief for each".to_owned());
    }
    if !variable(&brief.access.key_secret) {
        found.push(format!("access.key_secret: {NOT_A_NAME}"));
    }
    for (place, said) in [
        ("app.bundle_id", Some(&brief.app.bundle_id)),
        ("app.apple_id", brief.app.apple_id.as_ref()),
        ("access.key_id", Some(&brief.access.key_id)),
        ("access.issuer_id", brief.access.issuer_id.as_ref()),
    ] {
        if said.is_some_and(String::is_empty) {
            found.push(format!("{place}: what is it?"));
        }
    }
    // These stand in questions to the person, so none of them may hold words.
    let plain =
        |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)) && s.len() <= 155;
    if !plain(&brief.app.bundle_id) {
        found.push("app.bundle_id: letters, digits, dots and hyphens only".to_owned());
    }
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u32>().is_ok();
    if let Some(build) = &brief.release.build
        && (build.split('.').count() > 3 || !build.split('.').all(digits))
    {
        found.push(format!("release.build: \"{build}\" isn't one to three numbers with dots between"));
    }
    let version = &brief.release.version;
    if version.is_empty() || !version.split('.').all(|p| !p.starts_with('+') && p.parse::<u32>().is_ok()) {
        found.push(format!("release.version: \"{version}\" isn't numbers with dots between them"));
    }
}

/// A question about a part that is neither said nor left alone, or a doubt about one that is both.
fn ask(brief: &Brief, part: &str, place: &str, said: bool, found: &mut Vec<String>) {
    match (said, brief.leaves(part)) {
        (false, false) => found.push(format!("{place}: what should it be? Or add \"{part}\" to leave")),
        (true, true) => found.push(format!("{place}: the brief gives it and also says to leave it. Which?")),
        _ => {}
    }
}

fn release(brief: &Brief, r: &Release, found: &mut Vec<String>) {
    if r.first.is_none() {
        found.push("release.first: is this the first version on this platform? true or false".to_owned());
    }
    for (part, said) in [
        ("build", r.build.is_some()),
        ("release", r.release.is_some()),
        ("phased", r.phased.is_some()),
        ("copyright", r.copyright.is_some()),
    ] {
        ask(brief, part, &format!("release.{part}"), said, found);
    }
    match (r.release.as_deref(), r.date) {
        (Some("SCHEDULED"), None) => found.push("release.date: when should it be released?".to_owned()),
        (Some("SCHEDULED"), Some(date)) if moment(&date.to_string()).is_none() => {
            found.push(format!("release.date: {date} needs a day, a time and a time zone"));
        }
        (Some("SCHEDULED"), Some(date)) if !full_hour(&date.to_string()) => {
            found.push(format!("release.date: {date} isn't a full hour"));
        }
        (Some("SCHEDULED"), _) | (Some("MANUAL" | "AFTER_APPROVAL") | None, None) => {}
        (_, Some(_)) => found.push("release.date: only for release = \"SCHEDULED\"".to_owned()),
        (Some(other), None) => {
            found.push(format!("release.release: \"{other}\" isn't MANUAL, AFTER_APPROVAL or SCHEDULED"));
        }
    }
    if r.first == Some(true) && r.phased == Some(true) {
        found.push("release.phased: only for updates, and this is the first version".to_owned());
    }
}

fn texts(brief: &Brief, code: &str, language: &Language, found: &mut Vec<String>) {
    for (part, text) in language.texts() {
        let place = format!("language.{code}.{part}");
        if part == "whats_new" && brief.release.first == Some(true) {
            if text.is_some() {
                found.push(format!("{place}: a first version has none"));
            }
            continue;
        }
        ask(brief, part, &place, text.is_some(), found);
        let Some(text) = text else { continue };
        if text.is_empty() && NEEDED.contains(&part) {
            found.push(format!("{place}: Apple needs this, and it is empty"));
        }
        if ["TODO", "TBD"].contains(&text.as_str()) || text.contains("Lorem ipsum") {
            found.push(format!("{place}: still holds a placeholder"));
        }
        if part == "name" && text.chars().count() == 1 {
            found.push(format!("{place}: two characters is the least"));
        }
        if part.ends_with("_url") && !text.is_empty() && !text.starts_with("https://") {
            found.push(format!("{place}: \"{text}\" doesn't begin with https://"));
        }
        if let Some((_, most, of)) = LIMITS.iter().find(|l| l.0 == part) {
            let long = if *of == "bytes" { text.len() } else { text.chars().count() };
            if long > *most {
                found.push(format!("{place}: {long} {of}, and {most} is the most"));
            }
        }
    }
}

fn media(
    brief: &Brief,
    dir: &Path,
    place: &str,
    part: &str,
    slots: Option<&BTreeMap<String, Vec<String>>>,
    files: &mut Files,
    found: &mut Vec<String>,
) {
    ask(brief, part, place, slots.is_some(), found);
    let most = if part == "previews" { 3 } else { 10 };
    for (slot, names) in slots.into_iter().flatten() {
        if !slot.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            found.push(format!("{place}: \"{slot}\" isn't one of Apple's names for a slot"));
        }
        if names.len() > most {
            found.push(format!("{place}.{slot}: {} files, and {most} is the most", names.len()));
        }
        let mut seen: Vec<String> = Vec::new();
        for name in names {
            let media =
                match files.get(name).cloned().map_or_else(|| inside(dir, name).and_then(|p| open(&p)), Ok) {
                    Ok(media) => media,
                    Err(e) => {
                        found.push(format!("{place}.{slot}: {name}: {e}"));
                        continue;
                    }
                };
            if let Some(why) = unfit(part, &media) {
                found.push(format!("{place}.{slot}: {name}: {why}"));
            }
            if seen.contains(&media.mark) {
                found.push(format!("{place}.{slot}: {name}: the same picture is already in this slot"));
            }
            seen.push(media.mark.clone());
            files.insert(name.clone(), media);
        }
    }
}

fn unfit(part: &str, media: &Media) -> Option<String> {
    match (part, media.picture) {
        ("screenshots", None) => Some("not a PNG or JPEG".to_owned()),
        ("screenshots", Some(p)) if p.alpha => {
            Some("has an alpha channel, which Apple refuses. Save it without transparency".to_owned())
        }
        ("previews", Some(_)) => Some("a picture, and previews are videos".to_owned()),
        ("previews", None) => {
            let end = media.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let film = media.film && ["mov", "m4v", "mp4"].contains(&end.as_str());
            (!film).then(|| "not a .mov, .m4v or .mp4, by its name or by what is in it".to_owned())
        }
        _ => None,
    }
}

pub(crate) fn open(path: &Path) -> io::Result<Media> {
    let (mut hash, mut file) = (Hasher(Sha256::new(), Vec::new()), File::open(path)?);
    let size = io::copy(&mut file, &mut hash)?;
    let mark = hash.0.finalize().iter().take(10).fold(String::from("thirdhand-"), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    let begins = hash.1.get(4..8).unwrap_or_default();
    let film = [b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"].iter().any(|k| *k == begins);
    Ok(Media { path: path.to_owned(), size, mark, picture: picture::read(&hash.1), film })
}

/// Hashes a file of any length and keeps its beginning.
struct Hasher(Sha256, Vec<u8>);

impl io::Write for Hasher {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        // Longer than whatever cameras and editors put before the picture.
        if self.1.len() < 1 << 24 {
            self.1.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn ages(brief: &Brief, found: &mut Vec<String>) {
    let Some(answers) = &brief.age_rating else {
        return ask(brief, "age_rating", "age_rating", false, found);
    };
    ask(brief, "age_rating", "age_rating", true, found);
    for (question, often) in AGE {
        let choices = if *often { "NONE, INFREQUENT or FREQUENT" } else { "true or false" };
        match answers.get(*question) {
            None => found.push(format!("age_rating.{question}: {choices}?")),
            Some(Value::String(s)) if *often && OFTEN.contains(&s.as_str()) => {}
            Some(Value::Bool(_)) if !often => {}
            Some(other) => found.push(format!("age_rating.{question}: {other} isn't {choices}")),
        }
    }
    for name in answers.keys() {
        if !AGE.iter().any(|(q, _)| q == name) && !AGE_EXTRA.contains(&name.as_str()) {
            found.push(format!("age_rating.{name}: Apple has no such question"));
        }
    }
}

fn reviewer(review: &Review, key: &String, found: &mut Vec<String>) {
    for (part, text) in
        [("first_name", &review.first_name), ("last_name", &review.last_name), ("email", &review.email)]
    {
        if text.is_empty() {
            found.push(format!("review.{part}: whom should App Review ask for?"));
        }
    }
    let digits = review.phone.strip_prefix('+').unwrap_or("");
    if digits.len() < 7 || !digits.chars().all(|c| c.is_ascii_digit() || " -()".contains(c)) {
        found.push("review.phone: a number with + and the country first".to_owned());
    }
    if review.notes.len() > 4000 {
        found.push(format!("review.notes: {} bytes, and 4000 is the most", review.notes.len()));
    }
    let demo = review.demo_secrets.as_ref();
    if demo.is_some_and(|d| !variable(&d.name) || !variable(&d.password)) {
        found.push(format!("review.demo_secrets: {NOT_A_NAME}"));
    }
    if demo.is_some_and(|d| [&d.name, &d.password].contains(&key)) {
        found.push("review.demo_secrets: this is the key's name. App Review would get the key".to_owned());
    }
    if review.demo_needed != review.demo_secrets.is_some() {
        found.push(
            "review: demo_secrets names the demo account's secrets, exactly when demo_needed is true"
                .to_owned(),
        );
    }
}

const NOT_A_NAME: &str = "the name of an environment variable, in capitals such as ASC_KEY. If a secret itself was \
                          written here, take it out and replace it at Apple too";

/// Whether this can be the name of a variable. What isn't may be a secret, so it is never shown.
fn variable(name: &str) -> bool {
    let good = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    (1..=40).contains(&name.len())
        && name.chars().all(good)
        && !name.starts_with(|c: char| c.is_ascii_digit())
}
