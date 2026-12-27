//! Where a version stands on its way to App Review, by what Apple shows, and what comes next.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::apple::Apple;
use crate::brief::Brief;
use crate::look::id;
use crate::trouble::Trouble;

/// What the version needs next, by what Apple shows.
#[derive(Debug)]
pub(crate) enum Next {
    /// One of the steps.
    Step(Step),
    /// Nothing from us: Apple's own lists don't agree yet.
    Wait(String),
    /// It is submitted. The submission.
    Submitted(Value),
    /// Review is behind it.
    Past,
}

/// The requests, in their order. The second time, `Mend` comes instead of the first two.
#[derive(Clone, Debug)]
pub(crate) enum Step {
    /// Make a draft.
    Draft,
    /// Put the version into this draft.
    Add(Value),
    /// Mark this item as mended, in this submission that came back from App Review.
    Mend(Value, Value),
    /// Send this submission to App Review.
    Submit(Value),
}

impl Step {
    /// For people.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Step::Draft => "a draft submission",
            Step::Add(_) => "the version in the draft",
            Step::Mend(..) => "the mark that the version is mended",
            Step::Submit(_) => "the submission to App Review",
        }
    }
}

/// What Apple shows about the version and its submissions.
pub(crate) struct Seen {
    pub(crate) version: Value,
    /// The number of the build it carries.
    pub(crate) build: String,
    /// Every submission of this app and platform that isn't an unsent draft, with the time it was last sent.
    pub(crate) sent: BTreeSet<String>,
    /// The submissions that aren't over.
    open: Vec<Open>,
}

/// A submission that isn't over, with what is in it.
struct Open {
    submission: Value,
    items: Vec<Item>,
}

/// Something in a submission.
pub(crate) struct Item {
    thing: Value,
    /// Whether it is the brief's version.
    ours: bool,
    /// What it is, for people.
    pub(crate) name: String,
}

/// Where the version stands, and what comes next.
pub(crate) struct Stand {
    pub(crate) next: Next,
    pub(crate) version: Value,
    pub(crate) build: String,
    pub(crate) sent: BTreeSet<String>,
    /// Whether App Review sent its submission back.
    pub(crate) again: bool,
    /// When its submission was last sent, as Apple shows it.
    pub(crate) date: Option<String>,
    /// What else is in the same submission.
    pub(crate) beside: Vec<String>,
}

/// What can be in a submission, by Apple's name and for people.
const KINDS: &[(&str, &str)] = &[
    ("appStoreVersion", "version"),
    ("appCustomProductPageVersion", "custom product page, version"),
    ("appStoreVersionExperimentV2", "product page test"),
    ("appEvent", "in-app event"),
    ("appAssetLibraryImage", "picture of the library"),
    ("appAssetLibraryVideo", "video of the library"),
    ("backgroundAssetVersion", "background assets, version"),
    ("gameCenterAchievementVersion", "Game Center achievement, version"),
    ("gameCenterActivityVersion", "Game Center activity, version"),
    ("gameCenterChallengeVersion", "Game Center challenge, version"),
    ("gameCenterLeaderboardSetVersion", "Game Center leaderboard set, version"),
    ("gameCenterLeaderboardVersion", "Game Center leaderboard, version"),
    ("inAppPurchaseVersion", "in-app purchase, version"),
    ("subscriptionVersion", "subscription, version"),
    ("subscriptionGroupVersion", "subscription group, version"),
    ("retentionMessageVersion", "retention message"),
];

/// Apple's status of a version, a submission or something in one.
pub(crate) fn state(thing: &Value) -> &str {
    let about = &thing["attributes"];
    about["appVersionState"].as_str().or(about["state"].as_str()).unwrap_or("")
}

/// Apple's status of a submission. One that was sent before is no draft, whatever Apple calls it.
pub(crate) fn at(submission: &Value) -> &str {
    match state(submission) {
        "READY_FOR_REVIEW" if date(submission).is_some() => "UNRESOLVED_ISSUES",
        other => other,
    }
}

/// When a submission was last sent.
pub(crate) fn date(submission: &Value) -> Option<&str> {
    submission["attributes"]["submittedDate"].as_str()
}

/// Text from Apple, on one line.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads what Apple shows. Changes nothing.
pub(crate) fn see(apple: &Apple<'_>, app: &Value, brief: &Brief) -> Result<Option<Seen>, Trouble> {
    let (number, platform) = (&brief.release.version, &brief.app.platform);
    let of = |what: &str| apple.list(&format!("/v1/apps/{}/{what}?filter[platform]={platform}", id(app)));
    // The submissions first: if one is sent meanwhile, the version says so.
    let all = of("reviewSubmissions")?;
    let when = |s: &Value| format!("{} {}", id(s), date(s).unwrap_or(""));
    let sent = all.iter().filter(|s| !draft(s)).map(when).collect();
    let kinds: Vec<&str> = KINDS.iter().map(|k| k.0).collect();
    let mut open = Vec::new();
    for submission in all.into_iter().filter(|s| state(s) != "COMPLETE") {
        let path = format!("/v1/reviewSubmissions/{}/items?include={}", id(&submission), kinds.join(","));
        let (things, with) = apple.list_with(&path)?;
        let things = things.into_iter().filter(|i| state(i) != "REMOVED");
        let items = things.map(|t| Item { name: name(&t, &with), ours: false, thing: t }).collect();
        open.push(Open { submission, items });
    }
    let versions = of("appStoreVersions")?;
    let version = versions.into_iter().find(|v| v["attributes"]["versionString"] == number.as_str());
    let Some(version) = version else { return Ok(None) };
    for item in open.iter_mut().flat_map(|o| &mut o.items) {
        item.ours = item.thing["relationships"]["appStoreVersion"]["data"]["id"] == version["id"];
    }
    let build = apple.read(&format!("/v1/appStoreVersions/{}/build", id(&version)))?;
    let build = build["attributes"]["version"].as_str().unwrap_or("none").to_owned();
    Ok(Some(Seen { version, build, sent, open }))
}

/// What something in a submission is, as well as Apple says it.
fn name(item: &Value, with: &[Value]) -> String {
    let link = |k: &&(&str, &str)| item["relationships"][k.0]["data"]["id"].is_string();
    let Some((relation, kind)) = KINDS.iter().find(link) else {
        return "something this tool doesn't know".to_owned();
    };
    let to = &item["relationships"][relation]["data"];
    let thing = with.iter().find(|w| w["id"] == to["id"] && w["type"] == to["type"]);
    let about = thing.map_or(&Value::Null, |t| &t["attributes"]);
    let said = ["versionString", "referenceName", "name", "version"].iter().find_map(|n| match &about[n] {
        Value::String(text) => Some(one_line(text)),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    });
    format!("{kind} {}", said.unwrap_or_else(|| id(to).to_owned()))
}

/// Reads where the version stands.
pub(crate) fn stand(apple: &Apple<'_>, app: &Value, brief: &Brief) -> Result<Stand, Trouble> {
    let seen = see(apple, app, brief)?.ok_or_else(|| {
        Trouble::Failed(format!(
            "Apple has no version {} yet: app-store fill makes it",
            brief.release.version
        ))
    })?;
    let next = seen.next()?;
    let holder = seen.holder();
    let again = holder.is_some_and(|h| at(&h.submission) == "UNRESOLVED_ISSUES");
    let beside = holder.into_iter().flat_map(|h| &h.items).filter(|i| !i.ours);
    let beside = beside.map(|i| i.name.clone()).collect();
    let date = holder.and_then(|h| date(&h.submission)).map(str::to_owned);
    let Seen { version, build, sent, .. } = seen;
    Ok(Stand { next, version, build, sent, again, date, beside })
}

fn draft(submission: &Value) -> bool {
    at(submission) == "READY_FOR_REVIEW"
}

fn names<'a>(items: impl Iterator<Item = &'a Item>) -> String {
    items.map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ")
}

impl Seen {
    /// The submission that the version is in. One that was sent says more than a draft.
    fn holder(&self) -> Option<&Open> {
        let holders = self.open.iter().filter(|o| o.items.iter().any(|i| i.ours));
        holders.min_by_key(|o| draft(&o.submission))
    }

    /// The submission that the version is in.
    pub(crate) fn submission(&self) -> Option<&Value> {
        self.holder().map(|h| &h.submission)
    }

    /// What App Review rejected in it.
    pub(crate) fn rejected(&self) -> String {
        names(self.holder().into_iter().flat_map(|h| &h.items).filter(|i| state(&i.thing) == "REJECTED"))
    }

    /// What comes next for this version.
    fn next(&self) -> Result<Next, Trouble> {
        let person = |what: &str| Err(Trouble::Person(what.to_owned()));
        let wait = |what: &str| Ok(Next::Wait(what.to_owned()));
        let other_rejected = || {
            let what = Some(self.rejected()).filter(|r| !r.is_empty());
            person(&format!(
                "App Review rejected something else in its submission, so both wait: {}. The person mends it or \
                 removes it on App Store Connect, under App Review, where the message is too",
                what.as_deref().unwrap_or("Apple doesn't show what")
            ))
        };
        let holder = self.holder();
        let at = holder.map_or("", |h| at(&h.submission));
        let other = holder.is_some_and(|h| h.items.iter().any(|i| !i.ours && state(&i.thing) == "REJECTED"));
        match (state(&self.version), at) {
            (
                "PENDING_APPLE_RELEASE"
                | "PENDING_DEVELOPER_RELEASE"
                | "PROCESSING_FOR_DISTRIBUTION"
                | "READY_FOR_DISTRIBUTION"
                | "REPLACED_WITH_NEW_VERSION",
                _,
            ) => Ok(Next::Past),
            ("ACCEPTED", _) => other_rejected(),
            ("WAITING_FOR_REVIEW" | "IN_REVIEW", "UNRESOLVED_ISSUES") if other => other_rejected(),
            (
                "REJECTED" | "METADATA_REJECTED" | "READY_FOR_REVIEW" | "PREPARE_FOR_SUBMISSION",
                "UNRESOLVED_ISSUES",
            ) => holder.map_or_else(|| wait("Apple doesn't show its submission"), again),
            ("REJECTED" | "METADATA_REJECTED", "") => person(
                "App Review rejected this version, and Apple shows no submission that it could go back in. The person \
                 looks at it on App Store Connect, under App Review",
            ),
            ("WAITING_FOR_EXPORT_COMPLIANCE", _) => {
                person("Apple waits for the encryption papers of this build, on App Store Connect")
            }
            ("WAITING_FOR_REVIEW" | "IN_REVIEW", "WAITING_FOR_REVIEW" | "IN_REVIEW") => {
                Ok(Next::Submitted(holder.map(|h| h.submission.clone()).unwrap_or_default()))
            }
            ("WAITING_FOR_REVIEW" | "IN_REVIEW", _) => {
                wait("Apple doesn't show the submission of this version")
            }
            ("READY_FOR_REVIEW", "") => wait("Apple doesn't show the draft that this version is in"),
            ("READY_FOR_REVIEW", "READY_FOR_REVIEW") => match holder {
                Some(h) if h.items.iter().all(|i| i.ours) => {
                    Ok(Next::Step(Step::Submit(h.submission.clone())))
                }
                _ => person(&format!(
                    "the draft submission holds other things beside this version, which would be submitted with it: \
                     {}. The person looks at it on App Store Connect, under App Review",
                    names(holder.into_iter().flat_map(|h| &h.items).filter(|i| !i.ours))
                )),
            },
            ("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED", "") => {
                let drafts: Vec<_> = self.open.iter().filter(|o| draft(&o.submission)).collect();
                match drafts.iter().find(|o| o.items.is_empty()) {
                    Some(empty) => Ok(Next::Step(Step::Add(empty.submission.clone()))),
                    None if drafts.is_empty() => Ok(Next::Step(Step::Draft)),
                    None => person(&format!(
                        "Apple has a draft submission with other things in it: {}. The person submits it or empties \
                         it on App Store Connect, under App Review",
                        names(drafts.iter().flat_map(|o| &o.items))
                    )),
                }
            }
            (
                "PREPARE_FOR_SUBMISSION"
                | "DEVELOPER_REJECTED"
                | "READY_FOR_REVIEW"
                | "REJECTED"
                | "METADATA_REJECTED",
                _,
            ) => wait("Apple's status of the version doesn't fit its submission yet"),
            ("INVALID_BINARY", _) => {
                Err(Trouble::Refused("the build is invalid. Upload another one and fill it in".to_owned()))
            }
            // Apple may add names. One we don't know is never taken for done.
            (other, _) => {
                let other = if other.is_empty() { "no status" } else { other };
                person(&format!(
                    "whether this version was submitted can't be told: Apple shows {other} for it, which this tool \
                     doesn't know. The person looks at it on App Store Connect, under App Review"
                ))
            }
        }
    }
}

/// What comes next in a submission that App Review sent back with this version rejected.
fn again(at: &Open) -> Result<Next, Trouble> {
    let person = |what: String| Err(Trouble::Person(what));
    let others = |accepted: bool| {
        let is = move |i: &&Item| ["ACCEPTED", "APPROVED"].contains(&state(&i.thing)) == accepted;
        at.items.iter().filter(|i| !i.ours).filter(is)
    };
    if others(false).next().is_some() {
        return person(format!(
            "App Review sent this submission back, and there is something else in it that isn't accepted: {}. The \
             person mends it and sends the submission again, or removes it, on App Store Connect, under App Review",
            names(others(false))
        ));
    }
    let Some(item) = at.items.iter().find(|i| i.ours) else {
        return Ok(Next::Wait("Apple doesn't show the version in its submission".to_owned()));
    };
    match state(&item.thing) {
        "REJECTED" => Ok(Next::Step(Step::Mend(item.thing.clone(), at.submission.clone()))),
        "READY_FOR_REVIEW" => Ok(Next::Step(Step::Submit(at.submission.clone()))),
        other => person(format!(
            "App Review sent this submission back, and what it thinks of the version can't be told: Apple shows \
             {} for it. The person looks at it on App Store Connect, under App Review",
            if other.is_empty() { "no status" } else { other }
        )),
    }
}
