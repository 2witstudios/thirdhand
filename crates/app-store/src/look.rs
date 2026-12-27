//! Reads everything the brief talks about from Apple, and compares it. Nothing here changes anything.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::brief::{Brief, Categories, Language};
use crate::check::Files;
use crate::lists::AGE_EXTRA;
use crate::parts;
use crate::plan::{Act, Change, Plan, Waiting, Want, Write, link};
use crate::shots;
use crate::stood::{Read, Stood, Was};
use crate::told::AGE;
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
    /// Compare also a version that can't be changed now. Only for those who write none of it.
    pub locked: bool,
    /// Where the brief was read, and all of it as it was then. Only this is sent, whatever the file says later.
    pub source: (std::path::PathBuf, String),
}

/// Versions and app details in these states can be changed.
const OPEN: [&str; 5] =
    ["PREPARE_FOR_SUBMISSION", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED", "INVALID_BINARY"];

/// What to do about a version that waits in a draft, or was marked as mended in its old submission.
pub(crate) const IN_A_DRAFT: &str = "The version is ready in a submission that isn't sent, where this tool changes \
     nothing. To fill it in again, the person first takes it out of the draft, or presses Edit beside it if App Review \
     had rejected it: App Store Connect, App Review";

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
    let versions_at = format!("{path}/appStoreVersions?filter[platform]={}", brief.app.platform);
    let versions = apple.list(&versions_at)?;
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
        Some(version) if !is_open(version) && !ready.locked => {
            let state = &version["attributes"]["appVersionState"];
            let why = if state == "READY_FOR_REVIEW" { format!(". {IN_A_DRAFT}") } else { String::new() };
            plan.questions
                .push(format!("Version {} is {state} and can't be changed now{why}", release.version));
            return Ok(plan);
        }
        Some(version) => plan.patch(version, version_wants(brief), Read::List(versions_at)),
        None => {
            let also = json!({ "platform": brief.app.platform, "versionString": release.version });
            let mut wants = vec![Want("version".to_owned(), "versionString", json!(release.version))];
            wants.extend(version_wants(brief));
            let none = Was::Without("versionString", release.version.clone());
            plan.create("appStoreVersions", also, ("app", app), wants, Stood(Read::List(versions_at), none));
        }
    }
    // Before the version exists, the one before it stands in: Apple starts the new one with its texts. So what will
    // differ can be shown, and what is unclear can be asked, before anything is written.
    let before = others.iter().max_by_key(|v| v["attributes"]["createdDate"].as_str().unwrap_or(""));
    let mut next = Plan::default();
    let from = ours.or(before.copied()).unwrap_or(&Value::Null);
    let words_at = format!("/v1/appStoreVersions/{}/appStoreVersionLocalizations", id(from));
    let there = if from.is_null() { Vec::new() } else { apple.list(&words_at)? };
    let at = if ours.is_some() { &mut plan } else { &mut next };
    other_languages(brief, &there, "the version", at);
    languages(brief, (&there, &words_at), ("appStoreVersion", from), &VERSION_TEXTS, at);
    shots::look(apple, app, ready, &there, at)?;
    parts::phased(apple, brief, ours, at)?;
    parts::review(apple, ready, from, at)?;
    info(apple, &path, ready, ours.is_some(), &mut plan, &mut next)?;
    if ours.is_none() {
        if !from.is_null() {
            // Last, because texts are what people type: so the least time passes before the version is made.
            next.before.push(Stood::all(Read::List(words_at), &there));
        }
        next.of_the_next();
        // The new version gets what the one before has at that moment, so that is read once more right before.
        plan.before = std::mem::take(&mut next.before);
        plan.writes
            .iter_mut()
            .filter(|w| w.makes_the_version())
            .for_each(|w| w.stood.extend(plan.before.clone()));
    }
    let build = parts::build(apple, app, brief, ours, &mut plan)?;
    if let Some(build) = build {
        parts::testers(apple, app, brief, &build, &mut next)?;
        // Testers get the build at once, so they come when all the rest is as the brief says.
        if ours.is_some() && plan.writes.is_empty() && plan.waiting.is_empty() {
            plan.writes.append(&mut next.writes);
            plan.same.append(&mut next.same);
        }
    }
    plan.questions.append(&mut next.questions);
    plan.later.append(&mut next.later);
    plan.places.append(&mut next.places);
    plan.languages.append(&mut next.languages);
    plan.copied.append(&mut next.copied);
    plan.later.extend(next.writes.into_iter().flat_map(|w| w.changes));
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
fn languages(
    brief: &Brief,
    (there, path): (&[Value], &str),
    of: (&str, &Value),
    names: &[(&str, &str)],
    plan: &mut Plan,
) {
    for (code, language) in &brief.language {
        let wants = text_wants(code, language, names);
        match there.iter().find(|l| l["attributes"]["locale"] == code.as_str()) {
            Some(have) => plan.patch(have, wants, Read::List(path.to_owned())),
            None => {
                let kind =
                    if of.0 == "appInfo" { "appInfoLocalizations" } else { "appStoreVersionLocalizations" };
                if of.0 == "appInfo" && language.name.is_none() {
                    plan.questions.push(format!("language.{code}.name: a new language needs the app's name"));
                    continue;
                }
                plan.languages.insert(code.clone());
                let stood = Stood(Read::List(path.to_owned()), Was::Without("locale", code.clone()));
                plan.create(kind, json!({ "locale": code }), of, wants, stood);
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
fn info(
    apple: &Apple<'_>,
    path: &str,
    ready: &Ready,
    exists: bool,
    plan: &mut Plan,
    next: &mut Plan,
) -> Result<(), Trouble> {
    let brief = &ready.brief;
    let at = format!("{path}/appInfos?include={}", SLOTS.join(","));
    let infos = apple.list(&at)?;
    // Those on the store are the old ones, as long as there are others.
    let old = ["READY_FOR_DISTRIBUTION", "REPLACED_WITH_NEW_INFO"];
    let new = |i: &&Value| ready.locked && !old.iter().any(|s| i["attributes"]["state"] == *s);
    if let Some(info) = infos.iter().find(|i| is_open(i) || new(i)) {
        return details(apple, brief, (info, &at), plan);
    }
    // Apple makes one that can be changed together with the new version.
    let Some(info) = infos.first() else {
        plan.waiting.push(Waiting { what: "Apple shows no app details yet".to_owned(), soon: true });
        return Ok(());
    };
    let mut locked = Plan::default();
    details(apple, brief, (info, &at), &mut locked)?;
    if exists && !locked.writes.is_empty() {
        let names: Vec<String> = locked.writes.iter().map(Write::name).collect();
        plan.questions.push(format!(
            "Apple's app details can't be changed now, and the brief differs in: {}. Wait until the other version \
             is through, or leave these parts?",
            names.join(", ")
        ));
    }
    plan.questions.append(&mut locked.questions);
    if exists {
        plan.same.append(&mut locked.same);
    } else {
        next.writes.append(&mut locked.writes);
        next.same.append(&mut locked.same);
        next.languages.append(&mut locked.languages);
    }
    Ok(())
}

fn details(
    apple: &Apple<'_>,
    brief: &Brief,
    (info, infos): (&Value, &str),
    plan: &mut Plan,
) -> Result<(), Trouble> {
    let path = format!("/v1/appInfos/{}/appInfoLocalizations", id(info));
    let there = apple.list(&path)?;
    other_languages(brief, &there, "the app's name", plan);
    languages(brief, (&there, &path), ("appInfo", info), &APP_TEXTS, plan);
    if let Some(c) = &brief.categories {
        categories(c, (info, infos), plan);
    }
    if let Some(answers) = &brief.age_rating {
        let path = format!("/v1/appInfos/{}/ageRatingDeclaration", id(info));
        let have = apple.read(&path)?;
        for extra in AGE_EXTRA.iter().map(|e| e.0).filter(|e| !answers.contains_key(*e)) {
            if let Some(value) = have["attributes"][extra].as_str().filter(|v| !v.is_empty() && *v != "NONE")
            {
                let none = if extra.ends_with("verride") || extra.ends_with("V2") { "NONE" } else { "" };
                plan.questions
                    .push(format!("age_rating.{extra}: Apple has {value}. Say it, or \"{none}\" for none"));
            }
        }
        let wants = answers.iter().map(|(q, a)| Want(format!("{AGE}{q}"), q, a.clone()));
        plan.patch(&have, wants.collect(), Read::One(path));
    }
    Ok(())
}

pub(crate) const SLOTS: [&str; 6] = [
    "primaryCategory",
    "primarySubcategoryOne",
    "primarySubcategoryTwo",
    "secondaryCategory",
    "secondarySubcategoryOne",
    "secondarySubcategoryTwo",
];

/// One request sets the categories that differ. What the brief doesn't say stays, or is asked about.
fn categories(c: &Categories, (info, infos): (&Value, &str), plan: &mut Plan) {
    let has = |slot: &str| info["relationships"][slot]["data"]["id"].as_str().unwrap_or("").to_owned();
    let mut wants = Vec::new();
    for (n, (part, main, subs)) in
        [("primary", &c.primary, &c.primary_sub), ("secondary", &c.secondary, &c.secondary_sub)]
            .into_iter()
            .enumerate()
    {
        let slots = &SLOTS[n * 3..n * 3 + 3];
        wants.push((slots[0], main.clone()));
        if let Some(subs) = subs {
            let sub = |n: usize| subs.get(n).cloned().unwrap_or_default();
            wants.extend([(slots[1], sub(0)), (slots[2], sub(1))]);
        } else if !has(slots[1]).is_empty() || !has(slots[2]).is_empty() {
            plan.questions.push(format!(
                "categories.{part}_sub: Apple has {} {}. Say which there should be, or [] for none",
                has(slots[1]),
                has(slots[2])
            ));
        }
    }
    let mut data = link(info);
    let mut changes = Vec::new();
    for (slot, want) in wants {
        let have = has(slot);
        if have == want {
            plan.same.push(slot.to_owned());
            continue;
        }
        let to = json!({ "type": "appCategories", "id": want });
        data["relationships"][slot] = json!({ "data": if want.is_empty() { Value::Null } else { to } });
        let of = Some(id(info).to_owned());
        changes.push(Change { what: slot.to_owned(), of, have: json!(have), want: json!(want) });
    }
    if !changes.is_empty() {
        let act = Act::send("PATCH", format!("/v1/appInfos/{}", id(info)), json!({ "data": data }));
        let slots = changes.iter().map(|c| c.what.as_str());
        let stood = vec![Stood::thing(Read::List(infos.to_owned()), info, slots)];
        plan.writes.push(Write { changes, act, stood });
    }
}
