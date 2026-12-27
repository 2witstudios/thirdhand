//! Reads everything the brief talks about from Apple, and compares it. Nothing here changes anything.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::brief::{Brief, Language};
use crate::check::Files;
use crate::parts;
use crate::plan::{Act, Change, Plan, Want, Write, link};
use crate::shots;
use crate::trouble::Trouble;

/// A brief that has passed its check, with what it points to.
#[derive(Debug)]
pub struct Ready {
    /// The brief.
    pub brief: Brief,
    /// Its pictures and videos.
    pub files: Files,
    /// The demo account's name and password.
    pub demo: Option<(String, String)>,
}

/// Versions and app details in these states can be changed.
const OPEN: [&str; 5] =
    ["PREPARE_FOR_SUBMISSION", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED", "INVALID_BINARY"];

/// The texts that belong to the version, by the brief's name and Apple's.
const VERSION_TEXTS: [(&str, &str); 6] = [
    ("description", "description"),
    ("keywords", "keywords"),
    ("promotional_text", "promotionalText"),
    ("whats_new", "whatsNew"),
    ("support_url", "supportUrl"),
    ("marketing_url", "marketingUrl"),
];
/// The texts that belong to the app.
const APP_TEXTS: [(&str, &str); 3] =
    [("name", "name"), ("subtitle", "subtitle"), ("privacy_policy_url", "privacyPolicyUrl")];

/// Compares all of it.
pub fn look(apple: &Apple<'_>, app: &Value, ready: &Ready) -> Result<Plan, Trouble> {
    let mut plan = Plan::default();
    let brief = &ready.brief;
    let (path, release) = (format!("/v1/apps/{}", id(app)), &brief.release);
    let versions = apple.list(&format!("{path}/appStoreVersions?filter[platform]={}", brief.app.platform))?;
    let ours = versions.iter().find(|v| v["attributes"]["versionString"] == release.version.as_str());
    let others: Vec<&Value> = versions.iter().filter(|v| Some(*v) != ours).collect();
    if release.first.is_some_and(|first| first != others.is_empty()) {
        let has = others.iter().filter_map(|v| v["attributes"]["versionString"].as_str()).collect::<Vec<_>>();
        let has = if has.is_empty() { "none".to_owned() } else { has.join(", ") };
        let first = !others.is_empty();
        plan.questions.push(format!("release.first is {first}, and Apple's other versions are: {has}"));
    }
    if let Some(open) = others.iter().find(|v| ours.is_none() && is_open(v)) {
        plan.questions.push(format!(
            "Apple already has an unfinished version {}, and allows one at a time. Should the brief say that one, \
             or should the person delete it?",
            open["attributes"]["versionString"]
        ));
    }
    match ours {
        Some(version) if !is_open(version) => {
            plan.questions.push(format!(
                "Version {} is {} and can't be changed now",
                release.version, version["attributes"]["appVersionState"]
            ));
            return Ok(plan);
        }
        Some(version) => plan.patch(version, version_wants(brief)),
        None => {
            let also = json!({ "platform": brief.app.platform, "versionString": release.version });
            let mut wants = vec![Want("version".to_owned(), "versionString", json!(release.version))];
            wants.extend(version_wants(brief));
            plan.create("appStoreVersions", also, ("app", app), wants);
        }
    }
    // A new version starts with the languages of the one before, so its gaps can be asked about now.
    let before = others.iter().max_by_key(|v| v["attributes"]["createdDate"].as_str().unwrap_or(""));
    if let Some(from) = ours.or(before.copied()) {
        let list = format!("/v1/appStoreVersions/{}/appStoreVersionLocalizations", id(from));
        let there = apple.list(&list)?;
        other_languages(brief, &there, "the version", &mut plan);
        if ours.is_some() {
            languages(brief, &there, ("appStoreVersion", from), &VERSION_TEXTS, &mut plan);
            shots::look(apple, app, ready, &there, &mut plan)?;
        }
    }
    info(apple, &path, brief, ours.is_some(), &mut plan)?;
    parts::build(apple, app, brief, ours, &mut plan)?;
    if let Some(version) = ours {
        parts::phased(apple, brief, version, &mut plan)?;
        parts::review(apple, ready, version, &mut plan)?;
    }
    Ok(plan)
}

/// A thing's id.
pub(crate) fn id(thing: &Value) -> &str {
    thing["id"].as_str().unwrap_or("")
}

fn is_open(thing: &Value) -> bool {
    let a = &thing["attributes"];
    let state = a["appVersionState"].as_str().or(a["state"].as_str());
    state.is_some_and(|s| OPEN.contains(&s))
}

fn version_wants(brief: &Brief) -> Vec<Want<'static>> {
    let release = &brief.release;
    let mut wants = Vec::new();
    if let Some(copyright) = &release.copyright {
        wants.push(Want("copyright".to_owned(), "copyright", json!(copyright)));
    }
    if let Some(how) = &release.release {
        wants.push(Want("release".to_owned(), "releaseType", json!(how)));
        let date = release.date.map_or(Value::Null, |d| json!(d.to_string()));
        wants.push(Want("release date".to_owned(), "earliestReleaseDate", date));
    }
    wants
}

fn other_languages(brief: &Brief, there: &[Value], of: &str, plan: &mut Plan) {
    let codes = there.iter().filter_map(|l| l["attributes"]["locale"].as_str());
    let extra: Vec<&str> = codes.filter(|c| !brief.language.contains_key(*c)).collect();
    if !extra.is_empty() && !brief.leaves("other_languages") {
        plan.questions.push(format!(
            "Apple has {of} also in {}, which the brief doesn't mention. Add the texts, or add \
             \"other_languages\" to leave",
            extra.join(", ")
        ));
    }
}

/// Texts in every language of the brief, for the version or for the app.
fn languages(brief: &Brief, there: &[Value], of: (&str, &Value), names: &[(&str, &str)], plan: &mut Plan) {
    for (code, language) in &brief.language {
        let wants = text_wants(code, language, names);
        match there.iter().find(|l| l["attributes"]["locale"] == code.as_str()) {
            Some(have) => plan.patch(have, wants),
            None => {
                let kind =
                    if of.0 == "appInfo" { "appInfoLocalizations" } else { "appStoreVersionLocalizations" };
                if of.0 == "appInfo" && language.name.is_none() {
                    plan.questions.push(format!("language.{code}.name: a new language needs the app's name"));
                    continue;
                }
                plan.create(kind, json!({ "locale": code }), of, wants);
            }
        }
    }
}

fn text_wants<'a>(code: &str, language: &Language, names: &[(&str, &'a str)]) -> Vec<Want<'a>> {
    let texts: BTreeMap<&str, &Option<String>> = language.texts().into_iter().collect();
    let said = names.iter().filter_map(|(ours, apples)| Some((ours, apples, texts[ours].as_ref()?)));
    said.map(|(ours, apples, text)| Want(format!("{code} {ours}"), apples, json!(text))).collect()
}

/// What belongs to the app and not to a version: names, categories and the age rating.
fn info(apple: &Apple<'_>, path: &str, brief: &Brief, exists: bool, plan: &mut Plan) -> Result<(), Trouble> {
    const SLOTS: [&str; 6] = [
        "primaryCategory",
        "primarySubcategoryOne",
        "primarySubcategoryTwo",
        "secondaryCategory",
        "secondarySubcategoryOne",
        "secondarySubcategoryTwo",
    ];
    let infos = apple.list(&format!("{path}/appInfos?include={}", SLOTS.join(",")))?;
    let Some(info) = infos.iter().find(|i| is_open(i)) else {
        // Apple makes one that can be changed together with the new version.
        if exists {
            plan.questions.push("Apple has no app details that can be changed now".to_owned());
        }
        return Ok(());
    };
    let there = apple.list(&format!("/v1/appInfos/{}/appInfoLocalizations", id(info)))?;
    other_languages(brief, &there, "the app's name", plan);
    languages(brief, &there, ("appInfo", info), &APP_TEXTS, plan);
    if let Some(c) = &brief.categories {
        let sub = |list: &[String], n: usize| list.get(n).cloned().unwrap_or_default();
        let wants = [
            c.primary.clone(),
            sub(&c.primary_sub, 0),
            sub(&c.primary_sub, 1),
            c.secondary.clone(),
            sub(&c.secondary_sub, 0),
            sub(&c.secondary_sub, 1),
        ];
        let mut relationships = json!({});
        let mut changes = Vec::new();
        for (slot, want) in SLOTS.into_iter().zip(wants) {
            let have = info["relationships"][slot]["data"]["id"].as_str().unwrap_or("").to_owned();
            let data = json!({ "type": "appCategories", "id": want });
            relationships[slot] = json!({ "data": if want.is_empty() { Value::Null } else { data } });
            if have == want {
                plan.same.push(slot.to_owned());
            } else {
                changes.push(Change { what: slot.to_owned(), have: json!(have), want: json!(want) });
            }
        }
        if !changes.is_empty() {
            let mut data = link(info);
            data["relationships"] = relationships;
            let path = format!("/v1/appInfos/{}", id(info));
            plan.writes.push(Write { changes, act: Act::send("PATCH", path, json!({ "data": data })) });
        }
    }
    if let Some(answers) = &brief.age_rating {
        let have = apple.read(&format!("/v1/appInfos/{}/ageRatingDeclaration", id(info)))?;
        let wants = answers.iter().map(|(q, a)| Want(format!("age rating {q}"), q, a.clone()));
        plan.patch(&have, wants.collect());
    }
    Ok(())
}
