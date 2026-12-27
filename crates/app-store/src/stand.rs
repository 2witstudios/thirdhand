//! Where a version stands on its way to App Review, by what Apple shows, and what comes next.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::apple::Apple;
use crate::look::{Ready, id};
use crate::trouble::Trouble;

/// What the version needs next, by what Apple shows.
#[derive(Debug)]
pub(crate) enum Next {
    /// One of the three steps.
    Step(Step),
    /// Nothing from us: Apple's own lists don't agree yet.
    Wait(String),
    /// It is submitted. The submission.
    Submitted(Value),
    /// Review is behind it.
    Past,
}

/// The three requests, in their order.
#[derive(Clone, Debug)]
pub(crate) enum Step {
    /// Make a draft.
    Draft,
    /// Put the version into this draft.
    Add(Value),
    /// Send this draft to App Review.
    Submit(Value),
}

impl Step {
    /// For people.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Step::Draft => "a draft submission",
            Step::Add(_) => "the version in the draft",
            Step::Submit(_) => "the submission to App Review",
        }
    }
}

/// What Apple shows about the version and its submissions.
pub(crate) struct Stand {
    pub(crate) next: Next,
    pub(crate) version: Value,
    /// The number of the build it carries.
    pub(crate) build: String,
    /// Every submission of this app and platform that isn't an unsent draft.
    pub(crate) sent: BTreeSet<String>,
}

/// Apple's status of a version, a submission or something in one.
pub(crate) fn state(thing: &Value) -> &str {
    let about = &thing["attributes"];
    about["appVersionState"].as_str().or(about["state"].as_str()).unwrap_or("")
}

/// Reads where the version stands.
pub(crate) fn stand(apple: &Apple<'_>, app: &Value, ready: &Ready) -> Result<Stand, Trouble> {
    let (number, platform) = (&ready.brief.release.version, &ready.brief.app.platform);
    let of = |what: &str| apple.list(&format!("/v1/apps/{}/{what}?filter[platform]={platform}", id(app)));
    // The submissions first: if one is sent meanwhile, the version says so.
    let all = of("reviewSubmissions")?;
    let sent = all.iter().filter(|s| state(s) != "READY_FOR_REVIEW").map(|s| id(s).to_owned()).collect();
    let mut open = Vec::new();
    for submission in all.into_iter().filter(|s| state(s) != "COMPLETE") {
        let path = format!("/v1/reviewSubmissions/{}/items?include=appStoreVersion", id(&submission));
        let items = apple.list(&path)?.into_iter().filter(|i| state(i) != "REMOVED").collect();
        open.push((submission, items));
    }
    let versions = of("appStoreVersions")?;
    let version = versions.into_iter().find(|v| v["attributes"]["versionString"] == number.as_str());
    let version = version.ok_or_else(|| {
        Trouble::Failed(format!("Apple has no version {number} yet: app-store fill makes it"))
    })?;
    let build = apple.read(&format!("/v1/appStoreVersions/{}/build", id(&version)))?;
    let build = build["attributes"]["version"].as_str().unwrap_or("none").to_owned();
    Ok(Stand { next: next(&version, &open)?, version, build, sent })
}

/// What comes next for this version. `open` are the submissions that aren't over, each with what is in it.
fn next(version: &Value, open: &[(Value, Vec<Value>)]) -> Result<Next, Trouble> {
    let person = |what: &str| Err(Trouble::Person(what.to_owned()));
    let ours = |i: &Value| i["relationships"]["appStoreVersion"]["data"]["id"] == version["id"];
    let draft = |s: &Value| state(s) == "READY_FOR_REVIEW";
    let mut holders: Vec<_> = open.iter().filter(|(_, items)| items.iter().any(ours)).collect();
    // One that was sent says more than a draft.
    holders.sort_by_key(|(s, _)| draft(s));
    let holder = holders.first();
    let wait = |what: &str| Ok(Next::Wait(what.to_owned()));
    let at = holder.map_or("", |(s, _)| state(s));
    match (state(version), at) {
        (
            "PENDING_APPLE_RELEASE"
            | "PENDING_DEVELOPER_RELEASE"
            | "PROCESSING_FOR_DISTRIBUTION"
            | "READY_FOR_DISTRIBUTION"
            | "REPLACED_WITH_NEW_VERSION",
            _,
        ) => Ok(Next::Past),
        ("REJECTED" | "METADATA_REJECTED", _) => person(
            "App Review rejected this version. Its message is on App Store Connect, under App Review. Answering it and \
             submitting again isn't in this tool yet",
        ),
        ("ACCEPTED", _) | (_, "UNRESOLVED_ISSUES") => person(
            "App Review rejected something else in its submission, so this version waits too. The message is on \
             App Store Connect, under App Review",
        ),
        ("WAITING_FOR_EXPORT_COMPLIANCE", _) => {
            person("Apple waits for the encryption papers of this build, on App Store Connect")
        }
        ("WAITING_FOR_REVIEW" | "IN_REVIEW", "WAITING_FOR_REVIEW" | "IN_REVIEW") => {
            Ok(Next::Submitted(holder.map(|h| h.0.clone()).unwrap_or_default()))
        }
        ("WAITING_FOR_REVIEW" | "IN_REVIEW", _) => wait("Apple doesn't show the submission of this version"),
        ("READY_FOR_REVIEW", "") => wait("Apple doesn't show the draft that this version is in"),
        ("READY_FOR_REVIEW", "READY_FOR_REVIEW") => match holder {
            Some((draft, items)) if items.iter().all(ours) => Ok(Next::Step(Step::Submit(draft.clone()))),
            _ => person(
                "the draft submission holds other things beside this version, which would be submitted with it. \
                 The person looks at it on App Store Connect, under App Review",
            ),
        },
        ("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED", "") => {
            let drafts: Vec<_> = open.iter().filter(|(s, _)| draft(s)).collect();
            match drafts.iter().find(|(_, items)| items.is_empty()) {
                Some((draft, _)) => Ok(Next::Step(Step::Add(draft.clone()))),
                None if drafts.is_empty() => Ok(Next::Step(Step::Draft)),
                None => person(
                    "Apple has a draft submission with other things in it. The person submits it or empties it on \
                     App Store Connect, under App Review",
                ),
            }
        }
        ("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED" | "READY_FOR_REVIEW", _) => {
            wait("Apple's status of the version doesn't fit its submission yet")
        }
        ("INVALID_BINARY", _) => {
            Err(Trouble::Refused("the build is invalid. Upload another one and fill it in".to_owned()))
        }
        // Apple may add names. One we don't know is never taken for done.
        (other, _) => {
            let other = if other.is_empty() { "no status" } else { other };
            person(&format!(
                "whether this version was submitted can't be told: Apple shows {other} for it, which this tool doesn't \
                 know. The person looks at it on App Store Connect, under App Review"
            ))
        }
    }
}
