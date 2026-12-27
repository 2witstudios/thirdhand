//! Sends a build to Apple once, and stays until Apple has processed it.
//!
//! Before every step it looks at what Apple has. A build number can be used up only once, so an upload whose
//! beginning got lost is never begun again by itself: it stops and says so.

use std::collections::BTreeSet;
use std::path::Path;
use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::{Apple, encode};
use crate::brief::Brief;
use crate::check::Media;
use crate::fill::send_parts;
use crate::look::id;
use crate::own::Own;
use crate::person::{self, Yes};
use crate::plan::link;
use crate::project;
use crate::trouble::Trouble;
use crate::words::{line, list, pieces, question as parts};

/// How often to look for something that was sent and doesn't show: a minute at the usual pace.
const SHOWS: u32 = 12;
/// How often to look at a build Apple works on, with six pauses between: about 45 minutes.
const WORKS: u32 = 90;
/// How many connections may get lost.
const LOST: u32 = 5;

/// How far a build is at Apple.
enum Stage {
    /// Nothing of this version and number.
    Nothing,
    /// A place for it, with nothing complete in it.
    Reserved(Value),
    /// It arrived, and Apple works on it.
    Working,
    /// Processed.
    Ready,
}

/// What this run did.
#[derive(Default)]
struct Way {
    /// The place for the build was asked for.
    began: bool,
    /// The file's entry was asked for, or found.
    entered: bool,
    /// Apple was told that the file is complete.
    closed: bool,
    /// A write got lost, and no look has shown it since.
    unsure: bool,
}

/// Uploads the package unless Apple has the build. Ends when Apple has processed it.
pub(crate) fn upload(
    apple: &Apple<'_>,
    app: &Value,
    brief: &Brief,
    file: Result<Media, Trouble>,
    (yes, keeps): (Yes<'_>, Option<&Path>),
    say: &mut dyn FnMut(&str),
) -> Result<(), Trouble> {
    let build = brief.release.build.as_deref().unwrap_or("");
    let name = format!("build {build} of {} for {}", brief.release.version, brief.app.platform);
    // An earlier upload that Apple refused doesn't use up the number. Only one that fails now is news.
    let before = uploads(apple, app, brief)?;
    let mut old = BTreeSet::new();
    for upload in refused(&before) {
        let why = reasons(&upload["attributes"]["state"]);
        let same = file.as_ref().map_or(Ok(None), |f| holds(apple, upload, brief, f))?;
        say(&match same {
            Some(true) => {
                return Err(Trouble::Refused(format!(
                    "this very package, before: {why}. Mend it and build again"
                )));
            }
            Some(false) => format!("Apple refused another package of this number before: {why}"),
            None => format!(
                "Apple refused a package of this number before: {why}. Whether it was the one here can't be told"
            ),
        });
        old.insert(id(upload).to_owned());
    }
    let (mut way, mut sent, mut lost) = (Way::default(), false, 0);
    let (mut looks, mut works) = (0, 0);
    // What is sent, once there is something to send and the person agreed to it.
    let (mut own, mut doubt) = (None::<Own<'_>>, None);
    loop {
        let stage = stage(apple, app, brief, &old).map_err(|e| match e {
            Trouble::Failed(e) | Trouble::Person(e) if way.unsure => {
                Trouble::Unknown(format!("the upload of {name}. After that: {e}"))
            }
            e => e,
        })?;
        way.unsure &= matches!(stage, Stage::Nothing) || (way.entered && matches!(stage, Stage::Reserved(_)));
        // The number is used. By this package? If its place got our file, yes, even before Apple lists it.
        if matches!(stage, Stage::Ready | Stage::Working) && !sent && works == 0 {
            say(&format!("Apple has {name}"));
            doubt = known(apple, app, brief, file.as_ref().ok(), &name)?.filter(|_| !way.entered);
        }
        match stage {
            Stage::Ready => {
                if let Some(why) = doubt {
                    return Err(Trouble::Person(format!(
                        "{name} is at Apple and processed, but whether it is the right one can't be told: {why}. \
                         Is it the build you want? Then go on with app-store fill"
                    )));
                }
                let how = if sent || way.began { "It was uploaded now" } else { "It was there already" };
                say(&format!("{name} is at Apple and processed. {how}. Not submitted."));
                return Ok(());
            }
            Stage::Working => {
                if works == 0 {
                    say(&format!("Apple is working on {name}"));
                }
                works += 1;
                if works > WORKS {
                    return Err(Trouble::Failed(format!(
                        "{name} has arrived, and Apple is still working on it. Run this again later: it won't be \
                         uploaded twice"
                    )));
                }
                sleep(apple.pace.look * 6);
            }
            // It was begun or sent, and Apple doesn't show it yet.
            Stage::Nothing if way.began => wait(apple, &mut looks, &name, sent)?,
            Stage::Reserved(_) if sent => wait(apple, &mut looks, &name, sent)?,
            stage => {
                let file = file.as_ref().map_err(Clone::clone)?;
                if own.is_none() {
                    own.insert(Own::new(keeps)).take(file)?;
                    if let Yes::Person(person) = yes {
                        let told = testers(apple, app)?;
                        person.agrees(&question(app, brief, file, &told))?;
                        if testers(apple, app)? != told {
                            return Err(Trouble::Failed(
                                "Which testers get every build changed while the person was asked. Nothing was \
                                 uploaded. Run this again: it asks anew"
                                    .to_owned(),
                            ));
                        }
                        // Someone else may have uploaded it meanwhile.
                        continue;
                    }
                }
                let Some(own) = &own else { continue };
                let step = if let Stage::Reserved(place) = &stage {
                    say(&format!("sending {} ({} bytes)", file.path.display(), file.size));
                    send(apple, brief, place, (file, own), &mut way).map(|done| sent = done)
                } else {
                    say(&format!("beginning the upload of {name}"));
                    way.began = true;
                    begin(apple, app, brief)
                };
                match step {
                    Err(Trouble::Unknown(e)) if lost < LOST => {
                        lost += 1;
                        way.unsure = true;
                        say(&format!("lost    {e}. It may have arrived. Looking at what Apple has"));
                        sleep(apple.pace.look * 3);
                    }
                    Err(Trouble::Failed(e) | Trouble::Refused(e) | Trouble::Person(e)) if way.unsure => {
                        return Err(Trouble::Unknown(format!("the upload of {name}. After that: {e}")));
                    }
                    Err(e) => return Err(e),
                    Ok(()) if way.entered && !sent => wait(apple, &mut looks, &name, sent)?,
                    Ok(()) => way.unsure = false,
                }
            }
        }
    }
}

/// The TestFlight groups that get every build by themselves: Apple's id, the name, and whether anyone can join by a link.
fn testers(apple: &Apple<'_>, app: &Value) -> Result<Vec<(String, String, bool)>, Trouble> {
    let groups = apple.list(&format!("/v1/apps/{}/betaGroups", id(app)))?;
    let all = groups.iter().filter(|g| g["attributes"]["hasAccessToAllBuilds"] == true);
    let about = |g: &Value| {
        let name = g["attributes"]["name"].as_str().unwrap_or("?").to_owned();
        (id(g).to_owned(), name, g["attributes"]["publicLinkEnabled"] == true)
    };
    Ok(all.map(about).collect())
}

/// What the person says yes to. The version and the number are what Apple is told. What is in the package only its
/// builder knows: this tool built it, or somebody put it there.
fn question(app: &Value, brief: &Brief, file: &Media, testers: &[(String, String, bool)]) -> Vec<String> {
    let build = brief.release.build.as_deref().unwrap_or("");
    let (about, mut said) = person::about(app, |app| {
        format!(
            "Upload build {build} of version {} of {app} for {}?",
            brief.release.version, brief.app.platform
        )
    });
    said.push(line("That uses up this build number."));
    let (open, closed): (Vec<_>, Vec<_>) = testers.iter().partition(|t| t.2);
    let names = |all: Vec<&(String, String, bool)>| -> Vec<String> {
        all.into_iter().flat_map(|t| pieces(&t.1)).collect()
    };
    said.extend(list("These TestFlight groups get it at once:", names(closed)));
    said.extend(list("These too, and anyone with their public link:", names(open)));
    let mark = file.mark.trim_start_matches("thirdhand-");
    said.push(line(format!("The package has {} bytes and the fingerprint {mark}.", file.size)));
    said.push(line("What is inside the package wasn't checked."));
    parts(&about, &said)
}

/// Refuses when Apple has another package under this number, and says why when nobody can tell.
fn known(
    apple: &Apple<'_>,
    app: &Value,
    brief: &Brief,
    file: Option<&Media>,
    name: &str,
) -> Result<Option<String>, Trouble> {
    let Some(file) = file else {
        return Ok(Some(
            "there is no package here that was built for this brief and is unchanged".to_owned(),
        ));
    };
    let all = uploads(apple, app, brief)?;
    let mut said = Vec::new();
    for upload in all.iter().filter(|u| ["PROCESSING", "COMPLETE"].contains(&state(u))) {
        said.push(holds(apple, upload, brief, file)?);
    }
    if said.contains(&Some(true)) {
        return Ok(None);
    }
    if said.contains(&Some(false)) {
        return Err(Trouble::Failed(format!(
            "Apple has {name}, but another package than the one here. The number is used up: to upload this one, \
             give the brief a higher number and build again"
        )));
    }
    Ok(Some("Apple shows no file of it that this tool named".to_owned()))
}

/// Whether an upload is of this very file. None when it wasn't named by this tool, or Apple no longer says.
fn holds(apple: &Apple<'_>, upload: &Value, brief: &Brief, file: &Media) -> Result<Option<bool>, Trouble> {
    let files = apple.list(&format!("/v1/buildUploads/{}/buildUploadFiles", id(upload)))?;
    let names = files.iter().filter_map(|f| f["attributes"]["fileName"].as_str());
    let ours: Vec<&str> = names.filter(|n| n.starts_with("thirdhand-")).collect();
    Ok(ours.first().map(|n| *n == file_name(brief, file)))
}

/// Named by its content, so that what Apple has can be told apart.
fn file_name(brief: &Brief, file: &Media) -> String {
    format!("{}.{}", file.mark, project::package(&brief.app.platform).0)
}

fn wait(apple: &Apple<'_>, looks: &mut u32, name: &str, sent: bool) -> Result<(), Trouble> {
    *looks += 1;
    if *looks > SHOWS {
        let far = if sent { "the whole file was sent" } else { "nothing was sent that uses up the number" };
        return Err(Trouble::Unknown(format!(
            "the upload of {name}. Apple doesn't show it after several looks. Wait ten minutes and run this \
             again: it looks first, and {far}"
        )));
    }
    sleep(apple.pace.look);
    Ok(())
}

fn uploads(apple: &Apple<'_>, app: &Value, brief: &Brief) -> Result<Vec<Value>, Trouble> {
    apple.list(&format!(
        "/v1/apps/{}/buildUploads?filter[cfBundleShortVersionString]={}&filter[cfBundleVersion]={}&filter[platform]={}",
        id(app),
        encode(&brief.release.version),
        encode(brief.release.build.as_deref().unwrap_or("")),
        brief.app.platform
    ))
}

fn state(upload: &Value) -> &str {
    upload["attributes"]["state"]["state"].as_str().unwrap_or("")
}

fn refused(uploads: &[Value]) -> impl Iterator<Item = &Value> {
    uploads.iter().filter(|u| state(u) == "FAILED")
}

fn stage(apple: &Apple<'_>, app: &Value, brief: &Brief, old: &BTreeSet<String>) -> Result<Stage, Trouble> {
    let builds = apple.list(&format!(
        "/v1/builds?filter[app]={}&filter[version]={}&filter[preReleaseVersion.version]={}\
         &filter[preReleaseVersion.platform]={}",
        id(app),
        encode(brief.release.build.as_deref().unwrap_or("")),
        encode(&brief.release.version),
        brief.app.platform
    ))?;
    if let Some(build) = builds.first() {
        return match build["attributes"]["processingState"].as_str() {
            Some("VALID") => Ok(Stage::Ready),
            Some("PROCESSING") => Ok(Stage::Working),
            other => Err(Trouble::Refused(format!(
                "the build: it is {}. Its number is used up: give the brief a higher one and build again. \
                 Apple wrote the reasons to the team by email",
                other.unwrap_or("unknown")
            ))),
        };
    }
    let uploads = uploads(apple, app, brief)?;
    if let Some(new) = refused(&uploads).find(|u| !old.contains(id(u))) {
        return Err(Trouble::Refused(format!("the upload: {}", reasons(&new["attributes"]["state"]))));
    }
    if uploads.iter().any(|u| ["PROCESSING", "COMPLETE"].contains(&state(u))) {
        return Ok(Stage::Working);
    }
    let waiting = uploads.into_iter().find(|u| state(u) == "AWAITING_UPLOAD");
    Ok(waiting.map_or(Stage::Nothing, Stage::Reserved))
}

/// Apple's words about a refused upload.
fn reasons(state: &Value) -> String {
    let all = state["errors"].as_array().into_iter().flatten();
    let all: Vec<String> = all
        .map(|e| {
            let text = |name: &str| e[name].as_str().unwrap_or("").to_owned();
            format!("{} [{}]", text("description"), text("code"))
        })
        .collect();
    if all.is_empty() { "Apple gave no reason".to_owned() } else { all.join("; ") }
}

fn begin(apple: &Apple<'_>, app: &Value, brief: &Brief) -> Result<(), Trouble> {
    let body = json!({ "data": {
        "type": "buildUploads",
        "attributes": {
            "cfBundleShortVersionString": brief.release.version,
            "cfBundleVersion": brief.release.build,
            "platform": brief.app.platform
        },
        "relationships": { "app": { "data": link(app) } }
    } });
    apple.write("POST", "/v1/buildUploads", &body).map(drop)
}

/// Fills the place: the file's entry if there is none, its parts, and that it is complete. False when the entry
/// was asked for before and doesn't show yet, which is no reason to ask for another.
fn send(
    apple: &Apple<'_>,
    brief: &Brief,
    place: &Value,
    (file, own): (&Media, &Own<'_>),
    way: &mut Way,
) -> Result<bool, Trouble> {
    let kind = project::package(&brief.app.platform).1;
    let ours = file_name(brief, file);
    let there = apple.list(&format!("/v1/buildUploads/{}/buildUploadFiles", id(place)))?;
    let mine = there.iter().find(|f| f["attributes"]["fileName"] == ours.as_str());
    if let (None, Some(other)) = (mine, there.first()) {
        return Err(Trouble::Person(format!(
            "an upload of this build number was begun with another file ({}). Is someone else uploading it? If \
             not, give the brief a higher build number and build again",
            other["attributes"]["fileName"]
        )));
    }
    let entry = match mine {
        Some(entry) => {
            way.entered = true;
            // If what got lost is that the file is complete, an entry alone doesn't show it.
            way.unsure &= way.closed;
            entry.clone()
        }
        None if way.entered => return Ok(false),
        None => {
            way.entered = true;
            let body = json!({ "data": {
                "type": "buildUploadFiles",
                "attributes": { "assetType": "ASSET", "fileName": ours, "fileSize": file.size, "uti": kind },
                "relationships": { "buildUpload": { "data": link(place) } }
            } });
            apple.write("POST", "/v1/buildUploadFiles", &body)?["data"].take()
        }
    };
    if ["UPLOAD_COMPLETE", "COMPLETE"]
        .contains(&entry["attributes"]["assetDeliveryState"]["state"].as_str().unwrap_or(""))
    {
        return Ok(true);
    }
    send_parts(apple, (file, own), &entry["attributes"]["uploadOperations"])?;
    let body = json!({ "data": {
        "type": "buildUploadFiles", "id": entry["id"], "attributes": { "uploaded": true }
    } });
    way.closed = true;
    apple.write("PATCH", &format!("/v1/buildUploadFiles/{}", id(&entry)), &body).map(|_| true)
}
