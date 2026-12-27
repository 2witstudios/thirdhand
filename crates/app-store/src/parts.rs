//! The parts of a version that stand on their own: its build, its testers, its release and its review.

use serde_json::{Value, json};

use crate::apple::{Apple, encode};
use crate::brief::Brief;
use crate::look::{Ready, id};
use crate::plan::{Act, Change, Plan, Waiting, Want, Write, link};
use crate::stood::{Read, Stood, Was};
use crate::trouble::Trouble;

/// How a change is called that gives the build to a group, before the group's name.
pub(crate) const TESTERS: &str = "TestFlight group ";

/// How a group stands that doesn't have the build.
const CLOSED: &str = "not this build";
/// The same for one that anyone can join.
pub(crate) const OPEN: &str = "not this build, and a public link by which anyone can join";

/// The build: that Apple has it, its encryption, and that the version carries it. Returns it when it can be used.
pub(crate) fn build(
    apple: &Apple<'_>,
    app: &Value,
    brief: &Brief,
    ours: Option<&Value>,
    plan: &mut Plan,
) -> Result<Option<Value>, Trouble> {
    let Some(number) = &brief.release.build else { return Ok(None) };
    let (version, platform) = (&brief.release.version, &brief.app.platform);
    let builds = format!(
        "/v1/builds?filter[app]={}&filter[version]={}&filter[preReleaseVersion.version]={}\
         &filter[preReleaseVersion.platform]={platform}",
        id(app),
        encode(number),
        encode(version)
    );
    let found = apple.list(&builds)?;
    let name = format!("build {number} of {version}");
    let mut wait = |what: String, soon| plan.waiting.push(Waiting { what, soon });
    let Some(build) = found.first() else {
        wait(format!("{name} isn't at Apple yet: it has to be uploaded"), false);
        return Ok(None);
    };
    let about = &build["attributes"];
    match about["processingState"].as_str() {
        Some("VALID") if about["expired"] == true => {
            wait(format!("{name} has expired: upload a new one"), false);
            return Ok(None);
        }
        Some("VALID") => {}
        Some("PROCESSING") => {
            wait(format!("{name}: Apple is still working on it"), true);
            return Ok(None);
        }
        _ => {
            wait(format!("{name} is {} at Apple: upload a new one", about["processingState"]), false);
            return Ok(None);
        }
    }
    if let Some(encryption) = brief.encryption {
        let have = &about["usesNonExemptEncryption"];
        if have.is_boolean() && *have != encryption.uses_non_exempt {
            plan.questions.push(format!(
                "The build says {have} about encryption that needs papers, and the brief says {}. Which is true?",
                encryption.uses_non_exempt
            ));
        } else {
            let want = json!(encryption.uses_non_exempt);
            let want = Want("encryption".to_owned(), "usesNonExemptEncryption", want);
            plan.patch(build, vec![want], Read::List(builds));
        }
    }
    if about["buildAudienceType"] == "INTERNAL_ONLY" {
        plan.questions.push(format!("{name} was made for internal testing only and can't go to the store"));
        return Ok(None);
    }
    let change = |of: Option<&Value>, have| {
        let of = of.map(|v| id(v).to_owned());
        Change { what: "build".to_owned(), of, have, want: json!(number) }
    };
    let Some(ours) = ours else {
        plan.later.push(change(None, Value::Null));
        return Ok(Some(build.clone()));
    };
    let path = format!("/v1/appStoreVersions/{}/build", id(ours));
    let have = apple.read(&path)?;
    if have["id"] == build["id"] {
        plan.same.push("build".to_owned());
    } else {
        let mut data = link(ours);
        data["relationships"] = json!({ "build": { "data": link(build) } });
        let act = Act::send("PATCH", format!("/v1/appStoreVersions/{}", id(ours)), json!({ "data": data }));
        let was = have["id"].as_str().map(str::to_owned).into_iter().collect();
        let stood = Stood(Read::One(path), Was::Only(was));
        let change = change(Some(ours), have["attributes"]["version"].clone());
        plan.writes.push(Write::one(change, act, Some(stood)));
    }
    Ok(Some(build.clone()))
}

/// Who tests the build.
pub(crate) fn testers(
    apple: &Apple<'_>,
    app: &Value,
    brief: &Brief,
    build: &Value,
    plan: &mut Plan,
) -> Result<(), Trouble> {
    let Some(wanted) = &brief.testflight else { return Ok(()) };
    let groups_at = format!("/v1/apps/{}/betaGroups", id(app));
    let groups = apple.list(&groups_at)?;
    for name in &wanted.groups {
        let named: Vec<&Value> = groups.iter().filter(|g| g["attributes"]["name"] == name.as_str()).collect();
        let [group] = named[..] else {
            let (count, what) = (named.len(), format!("TestFlight group \"{name}\""));
            plan.questions.push(format!("{what}: Apple has {count} groups of that name, and it takes one"));
            continue;
        };
        let what = format!("{TESTERS}{name}");
        let path = format!("/v1/betaGroups/{}/relationships/builds", id(group));
        let all = group["attributes"]["hasAccessToAllBuilds"] == true;
        if all || apple.list(&path)?.iter().any(|b| b["id"] == build["id"]) {
            plan.same.push(what);
        } else {
            let act = Act::send("POST", path, json!({ "data": [link(build)] }));
            let have = if group["attributes"]["publicLinkEnabled"] == true { OPEN } else { CLOSED };
            let change =
                Change { what, of: Some(id(group).to_owned()), have: json!(have), want: json!("this build") };
            let stood = Stood::thing(Read::List(groups_at.clone()), group, ["name", "publicLinkEnabled"]);
            plan.writes.push(Write::one(change, act, Some(stood)));
        }
    }
    Ok(())
}

/// Whether the update goes to a growing share of people.
pub(crate) fn phased(
    apple: &Apple<'_>,
    brief: &Brief,
    ours: Option<&Value>,
    plan: &mut Plan,
) -> Result<(), Trouble> {
    let Some(want) = brief.release.phased else { return Ok(()) };
    // A new version has none.
    let version = ours.unwrap_or(&Value::Null);
    let at = format!("/v1/appStoreVersions/{}/appStoreVersionPhasedRelease", id(version));
    let have = if ours.is_some() { apple.read(&at)? } else { Value::Null };
    let what = "phased".to_owned();
    match (have.is_null(), want) {
        (true, false) | (false, true) => plan.same.push(what),
        (true, true) => {
            let mut data = json!({ "type": "appStoreVersionPhasedReleases" });
            data["attributes"] = json!({ "phasedReleaseState": "INACTIVE" });
            data["relationships"] = json!({ "appStoreVersion": { "data": link(version) } });
            let act =
                Act::send("POST", "/v1/appStoreVersionPhasedReleases".to_owned(), json!({ "data": data }));
            let change = Change { what, of: None, have: Value::Null, want: json!(true) };
            plan.writes.push(Write::one(change, act, Some(Stood::nothing(at))));
        }
        (false, false) => {
            let this = id(&have).to_owned();
            let act = Act::send("DELETE", format!("/v1/appStoreVersionPhasedReleases/{this}"), Value::Null);
            let change = Change { what, of: Some(this.clone()), have: json!(true), want: json!(false) };
            let stood = Stood(Read::One(at), Was::Only(vec![this]));
            plan.writes.push(Write::one(change, act, Some(stood)));
        }
    }
    Ok(())
}

/// What App Review needs.
pub(crate) fn review(
    apple: &Apple<'_>,
    ready: &Ready,
    version: &Value,
    plan: &mut Plan,
) -> Result<(), Trouble> {
    let Some(review) = &ready.brief.review else { return Ok(()) };
    let at = format!("/v1/appStoreVersions/{}/appStoreReviewDetail", id(version));
    let have = if version.is_null() { Value::Null } else { apple.read(&at)? };
    let there: &[Value] = if have.is_null() { &[] } else { std::slice::from_ref(&have) };
    if !version.is_null() {
        plan.before.push(Stood::all(Read::One(at.clone()), there));
    }
    // Apple gives the old account back in plain text.
    apple.keep_secret(&have["attributes"]["demoAccountName"]);
    apple.keep_secret(&have["attributes"]["demoAccountPassword"]);
    let (name, password) = ready.demo.clone().unwrap_or_default();
    let wants = [
        ("first name", "contactFirstName", json!(review.first_name)),
        ("last name", "contactLastName", json!(review.last_name)),
        ("email", "contactEmail", json!(review.email)),
        ("phone", "contactPhone", json!(review.phone)),
        ("notes", "notes", json!(review.notes)),
        ("demo needed", "demoAccountRequired", json!(review.demo_needed)),
        ("demo name", "demoAccountName", json!(name)),
        ("demo password", "demoAccountPassword", json!(password)),
    ];
    let wants = wants.into_iter().map(|(what, name, v)| Want(format!("review {what}"), name, v)).collect();
    if have.is_null() {
        plan.create(
            "appStoreReviewDetails",
            json!({}),
            ("appStoreVersion", version),
            wants,
            Stood::nothing(at),
        );
    } else {
        plan.patch(&have, wants, Read::One(at));
    }
    Ok(())
}
