//! Submits the version for review, once.
//!
//! Nothing about a submission is kept here. Each step is the one that what Apple shows asks for, so a run that ended
//! anywhere is finished by the next one. No step is sent twice in one run, and none before a look at Apple. The code
//! stands for the brief, the build and all that was submitted before, so it is good for one submission: when that one
//! was rejected or taken back, the old code no longer fits. Like `store`'s, it isn't a person's yes.

use std::collections::BTreeSet;
use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::look::{Ready, id, look};
use crate::plan::{Plan, link};
use crate::shop;
use crate::trouble::Trouble;

/// How often to look for what Apple doesn't show yet, more and more slowly: about ten minutes in all.
const LOOKS: u32 = 30;

/// What the version needs next, by what Apple shows.
#[derive(Debug)]
enum Next {
    /// One of the three steps.
    Step(Step),
    /// Nothing from us: Apple's own lists don't agree yet.
    Wait(String),
    /// It is submitted. The submission.
    Submitted(Value),
    /// Review is behind it. Its status.
    Past(String),
}

/// The three requests, in their order.
#[derive(Clone, Debug)]
enum Step {
    /// Make a draft.
    Draft,
    /// Put the version into this draft, which locks it.
    Add(Value),
    /// Send this draft to App Review.
    Submit(Value),
}

impl Step {
    fn name(&self) -> &'static str {
        match self {
            Step::Draft => "a draft submission",
            Step::Add(_) => "the version in the draft",
            Step::Submit(_) => "the submission to App Review",
        }
    }
}

/// What Apple shows about the version and its submissions.
struct Stand {
    next: Next,
    version: Value,
    /// Every submission of this app and platform that isn't an unsent draft.
    sent: BTreeSet<String>,
}

/// Names what would be submitted, with a code for it. With that code, submits it and stays until Apple shows it.
pub(crate) fn submit(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    text: &str,
    code: Option<&str>,
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    let release = &ready.brief.release;
    let Some(build) = &release.build else {
        return Ok(crate::questions(&["release.build: which build should be submitted?".to_owned()], say));
    };
    let name = format!("{} {} build {build}", ready.brief.app.bundle_id, release.version);
    let stand = stand(apple, app, ready)?;
    if let Next::Past(status) = &stand.next {
        say(&format!("{name} is {status} at Apple. It was submitted before. Nothing was changed."));
        return Ok(0);
    }
    let plan = compare(apple, app, ready)?;
    let good = plan.done();
    if let Next::Submitted(submission) = &stand.next {
        if !good {
            crate::report(&plan, 0, say);
            say(&format!(
                "It was submitted all the same, with what Apple has. {}",
                proof(&name, &stand, submission)
            ));
            return Ok(1);
        }
        say(&proof(&name, &stand, submission));
        return Ok(0);
    }
    let ends = crate::report(&plan, 0, say);
    if !good {
        return Ok(ends);
    }
    let code_of = |stand: &Stand| {
        let marks = ready.files.values().map(|f| f.mark.clone());
        let lines = [name.clone(), id(app).to_owned(), id(&stand.version).to_owned(), text.to_owned()];
        shop::code(lines.into_iter().chain(marks).chain(stand.sent.iter().cloned()))
    };
    let ours = code_of(&stand);
    if code != Some(&ours) {
        let how = release.release.as_deref().unwrap_or("as Apple has it");
        let date = release.date.map(|d| format!(" on {d}")).unwrap_or_default();
        say(&format!(
            "submit  {name}, for {}. After approval it goes out: {how}{date}",
            ready.brief.app.platform
        ));
        if stand.version["attributes"]["appVersionState"] == "DEVELOPER_REJECTED" {
            say("submit  This version was submitted before and taken back");
        }
        say("submit  What this tool can't see: whether the App Privacy answers are published and still true");
        if code.is_some() {
            say(
                "The code is for something else: the brief, the build or the submissions changed. Nothing was submitted.",
            );
        }
        say(&format!("code    {ours}   submits exactly this, once"));
        return Ok(1);
    }
    apple.may_submit();
    match go(apple, app, ready, &ours, &code_of, say)? {
        Ok(stand) => {
            let Next::Submitted(submission) = &stand.next else { return Ok(1) };
            say(&proof(&name, &stand, submission));
            Ok(0)
        }
        Err(plan) => {
            let ends = crate::report(&plan, apple.writes(), say);
            say(
                "Not submitted: this changed after it was compared. The version is in a draft and locked. The person \
                 removes it from the draft on App Store Connect, under App Review, before it can be filled in again.",
            );
            Ok(ends)
        }
    }
}

/// Takes the steps. Ends with what Apple shows once it is submitted, or with what turned out to differ.
fn go(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    code: &str,
    code_of: &dyn Fn(&Stand) -> String,
    say: &mut dyn FnMut(&str),
) -> Result<Result<Stand, Plan>, Trouble> {
    // The steps this run has sent, and how the last of them ended if it wasn't with a yes.
    let mut sent: Vec<&'static str> = Vec::new();
    let mut trouble: Option<Trouble> = None;
    let (mut looks, mut compared) = (0, false);
    loop {
        // Whatever ends this after a step was sent, that step may have been the last one.
        let unknown = |e: Trouble| match sent.last() {
            Some(name) => Trouble::Unknown(format!("{name}. After that: {e}")),
            None => e,
        };
        let now = stand(apple, app, ready).map_err(unknown)?;
        let wait = match &now.next {
            Next::Submitted(_) => return Ok(Ok(now)),
            Next::Past(status) => {
                return Err(Trouble::Failed(format!("the version is {status} at Apple now")));
            }
            Next::Wait(what) => what.clone(),
            Next::Step(step) if sent.contains(&step.name()) => match trouble.take() {
                // Refused, and Apple shows no other reason for it: that is the answer.
                Some(Trouble::Refused(e)) => return Err(Trouble::Refused(e)),
                other => {
                    trouble = other;
                    format!("Apple doesn't show {}", step.name())
                }
            },
            Next::Step(_) if code_of(&now) != code => {
                return Err(Trouble::OutOfBounds(
                    "something was submitted since the code was given".to_owned(),
                ));
            }
            Next::Step(Step::Submit(_)) if !compared => {
                // The version is locked now. What is compared from here on is what App Review gets.
                let plan = compare(apple, app, ready).map_err(unknown)?;
                if !plan.done() {
                    return Ok(Err(plan));
                }
                compared = true;
                continue;
            }
            Next::Step(step) => {
                sent.push(step.name());
                match make(apple, app, ready, &now.version, step) {
                    Ok(()) => say(&format!("wrote   {}", step.name())),
                    Err(Trouble::Unknown(e)) => {
                        say(&format!("lost    {}: {e}. Looking at what Apple has", step.name()));
                        trouble = Some(Trouble::Unknown(e));
                    }
                    // Someone else may have taken this very step.
                    Err(Trouble::Refused(e)) => trouble = Some(Trouble::Refused(e)),
                    Err(e) => return Err(e),
                }
                looks = 0;
                continue;
            }
        };
        looks += 1;
        if looks > LOOKS {
            return Err(if sent.is_empty() { Trouble::Failed(wait) } else { Trouble::Unknown(wait) });
        }
        sleep(apple.pace.look * (1 + looks / 5));
    }
}

fn make(apple: &Apple<'_>, app: &Value, ready: &Ready, version: &Value, step: &Step) -> Result<(), Trouble> {
    let (method, path, data) = match step {
        Step::Draft => {
            let about = json!({ "platform": ready.brief.app.platform });
            let data = json!({ "type": "reviewSubmissions", "attributes": about,
                "relationships": { "app": { "data": link(app) } } });
            ("POST", "/v1/reviewSubmissions".to_owned(), data)
        }
        Step::Add(draft) => {
            let data = json!({ "type": "reviewSubmissionItems", "relationships": {
                "reviewSubmission": { "data": link(draft) }, "appStoreVersion": { "data": link(version) } } });
            ("POST", "/v1/reviewSubmissionItems".to_owned(), data)
        }
        Step::Submit(draft) => {
            let mut data = link(draft);
            data["attributes"] = json!({ "submitted": true });
            ("PATCH", format!("/v1/reviewSubmissions/{}", id(draft)), data)
        }
    };
    apple.write(method, &path, &json!({ "data": data })).map(drop)
}

/// The whole brief beside what Apple has, also when the version is locked.
fn compare(apple: &Apple<'_>, app: &Value, ready: &Ready) -> Result<Plan, Trouble> {
    let mut plan = look(apple, app, ready)?;
    plan.take_store(shop::look(apple, app, &ready.brief)?);
    Ok(plan)
}

fn state(thing: &Value) -> &str {
    let about = &thing["attributes"];
    about["appVersionState"].as_str().or(about["state"].as_str()).unwrap_or("")
}

/// Reads where the version stands.
fn stand(apple: &Apple<'_>, app: &Value, ready: &Ready) -> Result<Stand, Trouble> {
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
    Ok(Stand { next: next(&version, &open)?, version, sent })
}

/// What comes next for this version. `open` are the submissions that aren't over, each with what is in it.
fn next(version: &Value, open: &[(Value, Vec<Value>)]) -> Result<Next, Trouble> {
    let person = |what: &str| Err(Trouble::Person(what.to_owned()));
    let holds = |i: &Value| i["relationships"]["appStoreVersion"]["data"]["id"] == version["id"];
    let holder = open.iter().find(|(_, items)| items.iter().any(holds));
    let wait = |what: &str| Ok(Next::Wait(what.to_owned()));
    let at = holder.map_or("", |(s, _)| state(s));
    match (state(version), at) {
        ("REJECTED" | "METADATA_REJECTED", _) | (_, "UNRESOLVED_ISSUES") => person(
            "App Review rejected this version. Its message is on App Store Connect, under App Review. Answering it and \
             submitting again isn't in this tool yet",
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
            Some((draft, items)) if items.len() == 1 => Ok(Next::Step(Step::Submit(draft.clone()))),
            _ => person(
                "the draft submission holds other things beside this version, which would be submitted with it. \
                 The person looks at it on App Store Connect, under App Review",
            ),
        },
        ("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED", "") => {
            let drafts: Vec<_> = open.iter().filter(|(s, _)| state(s) == "READY_FOR_REVIEW").collect();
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
        (
            past @ ("ACCEPTED"
            | "PENDING_APPLE_RELEASE"
            | "PENDING_DEVELOPER_RELEASE"
            | "PROCESSING_FOR_DISTRIBUTION"
            | "READY_FOR_DISTRIBUTION"
            | "REPLACED_WITH_NEW_VERSION"),
            _,
        ) => Ok(Next::Past(past.to_owned())),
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

/// Apple's own words for it. This line, and nothing else, says that it is submitted.
fn proof(name: &str, stand: &Stand, submission: &Value) -> String {
    format!(
        "Submitted: {name} is {} at Apple. Submission {}, sent {}.",
        state(&stand.version),
        id(submission),
        submission["attributes"]["submittedDate"].as_str().unwrap_or("at a time Apple doesn't show")
    )
}
