//! Closes the gap between Apple and the brief: look, write what differs, look again, until nothing differs. What may be
//! written is settled before the first write.
//!
//! After a lost connection it looks before anything else. So a write that arrived is found, and never repeated.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::ask;
use crate::check::Media;
use crate::kept;
use crate::live::{Live, live};
use crate::look::{Ready, look};
use crate::own::Own;
use crate::person::Yes;
use crate::plan::{Act, Plan, Write};
use crate::told::{self, Told, UPLOAD};
use crate::trouble::Trouble;

/// How many writes may get lost before we call the connection bad.
const LOST: u32 = 5;
/// How often to look for something Apple is working on, more and more slowly: about ten minutes in all.
const LOOKS: u32 = 30;
/// How often to look for a lost write, with nothing else to do, before it counts as never arrived.
const MISSING: u32 = 6;

/// How often the person is asked at most when Apple has something else after each yes.
const ASKED: u32 = 3;

/// Fills in the version. Reads everything, asks once for all of it, keeps what goes, and then carries out only that.
/// Returns the last look, which says what is still open.
pub(crate) fn fill(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    (yes, keeps, now): (Yes<'_>, Option<&Path>, u64),
    say: &mut dyn FnMut(&str),
) -> Result<Plan, Trouble> {
    let settled = || {
        let mut plan = look(apple, app, ready)?;
        // What Apple is still working on can't be planned with.
        for n in 0..LOOKS {
            if !plan.waiting.iter().any(|w| w.soon) {
                break;
            }
            sleep(apple.pace.look * (1 + n / 5));
            plan = look(apple, app, ready)?;
        }
        Ok::<_, Trouble>(plan)
    };
    let mut plan = settled()?;
    let (mut own, mut asked) = (Own::new(keeps), 0);
    loop {
        if !plan.questions.is_empty() || plan.writes.is_empty() {
            return Ok(plan);
        }
        for media in plan.changes().filter_map(|c| ready.files.get(c.what.strip_prefix(UPLOAD)?)) {
            own.take(media)?;
        }
        let Yes::Person(person) = yes else { break };
        person.agrees(&ask::fill(app, ready, &plan, &apple.quotes()))?;
        // They had ten minutes. A plan that is only partly right by now isn't begun, and the new one is asked anew.
        if std::fs::read_to_string(&ready.source.0).ok().as_ref() != Some(&ready.source.1) {
            return Err(Trouble::Failed(
                "the brief was changed while the person was asked. Nothing was done. Run this again"
                    .to_owned(),
            ));
        }
        let now = settled()?;
        let other = plan.unlike(&now);
        if other.is_empty() {
            break;
        }
        other.iter().for_each(|o| say(&format!("changed {o}")));
        asked += 1;
        if asked == ASKED {
            return Err(Trouble::Failed(
                "this changes each time the person is asked. Nothing was done".to_owned(),
            ));
        }
        say("Somebody changed this while the person was asked. Nothing was done yet. They are asked again");
        plan = now;
    }
    let replaced = told::replaced(&plan);
    if !replaced.is_empty() {
        let file = kept::keep(keeps, &ready.brief, &replaced, now)?;
        say(&format!("kept    what is replaced: {}", file.display()));
    }
    until_same(apple, &mut || look(apple, app, ready), &Bound::Planned(&Told::of(&plan), &own), say)
}

/// What may be written.
pub(crate) enum Bound<'a> {
    /// Only these changes, word for word, and only while people can get the app or not, as it was said.
    Seen(&'a BTreeSet<String>, &'a Value, Live),
    /// What was planned, with files only from here.
    Planned(&'a Told, &'a Own<'a>),
}

/// Looks, writes what differs, and looks again until nothing does.
pub(crate) fn until_same(
    apple: &Apple<'_>,
    look: &mut dyn FnMut() -> Result<Plan, Trouble>,
    bound: &Bound<'_>,
    say: &mut dyn FnMut(&str),
) -> Result<Plan, Trouble> {
    // The changes Apple accepted, the writes it refused, and those that got lost.
    let (mut accepted, mut refused) = (BTreeSet::<String>::new(), BTreeSet::<String>::new());
    let mut missing: BTreeMap<String, u32> = BTreeMap::new();
    let (mut lost, mut looks, mut moved) = (0, 0, 0);
    let told = if let Bound::Planned(told, _) = bound { Some(*told) } else { None };
    loop {
        // Whatever ends this while a write is missing, that write may have arrived.
        let plan = look().map_err(|e| match missing.keys().next() {
            Some(name) => Trouble::Unknown(format!("{name}. After that: {e}")),
            None => e,
        })?;
        let open: Vec<&Write> = plan.writes.iter().filter(|w| !refused.contains(&w.name())).collect();
        let settled = open.is_empty() && !plan.waiting.iter().any(|w| w.soon);
        // While a write is missing nothing else is sent: the others may need it.
        missing.retain(|name, n| *n > 0 && open.iter().any(|w| w.name() == *name));
        if let (Some(question), Some(name)) = (plan.questions.first(), missing.keys().next()) {
            return Err(Trouble::Unknown(format!("{name}. After that, a question came up: {question}")));
        }
        if !plan.questions.is_empty() || settled {
            return Ok(plan);
        }
        // What Apple accepted isn't sent again, even if it doesn't show yet. The rest goes on.
        let now = open.into_iter().filter(|w| {
            let done = w.changes.iter().all(|c| accepted.contains(&c.what));
            !done && missing.is_empty()
        });
        let now: Vec<&Write> = now.collect();
        if now.is_empty() {
            looks += 1;
            if looks > LOOKS {
                let gone = missing.into_keys().next();
                return gone.map_or(Ok(plan), |name| Err(Trouble::Unknown(name)));
            }
            missing.values_mut().for_each(|n| *n = n.saturating_sub(1));
            sleep(apple.pace.look * (1 + looks / 5));
            continue;
        }
        let strange = match bound {
            Bound::Seen(seen, ..) => now.iter().flat_map(|w| &w.changes).find(|c| !seen.contains(&c.exact())),
            Bound::Planned(told, _) => now.iter().find_map(|w| told.lacks(w, &plan)),
        };
        let another = told.is_some_and(|t| t.starts_from_another(&plan));
        if (another || strange.is_some()) && !accepted.is_empty() {
            // The person hears how far it got.
            plan.changes().for_each(|c| say(&format!("left    {}", c.what)));
        }
        if another {
            return Err(Trouble::OutOfBounds(
                "the version before changed since this was planned, and Apple starts the new one with its texts and \
                 pictures. No version was made. Run this again: it makes a new plan"
                    .to_owned(),
            ));
        }
        if let Some(new) = strange {
            return Err(Trouble::OutOfBounds(format!(
                "a change that wasn't planned, because somebody else changed this meanwhile: {new}. Stopped there. \
                 Run this again: it makes a new plan"
            )));
        }
        for write in now {
            let mut holds = true;
            for stood in &write.stood {
                holds = holds && stood.holds(apple, told)?;
            }
            if let Bound::Seen(_, app, was) = bound
                && live(apple, app)? != *was
            {
                return Err(Trouble::Failed(
                    "Whether the app is on the App Store changed since this was planned. Stopped there. Run this again: \
                     it makes a new plan"
                        .to_owned(),
                ));
            }
            if !holds {
                // The next look tells what it is now, and whether that was planned.
                moved += 1;
                if moved > LOOKS {
                    let name = write.name();
                    return Err(Trouble::Failed(format!("Apple shows {name} in two ways. Stopped there")));
                }
                sleep(apple.pace.look);
                break;
            }
            told.iter().for_each(|t| t.sends(write));
            match make(apple, &write.act, bound) {
                Ok(()) => {
                    accepted.extend(write.changes.iter().map(|c| c.what.clone()));
                    write.changes.iter().for_each(|c| say(&format!("wrote   {c}")));
                }
                Err(Trouble::Unknown(e)) if lost < LOST => {
                    lost += 1;
                    missing.insert(write.name(), MISSING);
                    say(&format!(
                        "lost    {}: {e}. It may have arrived. Looking at what Apple has",
                        write.name()
                    ));
                    // It may still be on its way.
                    sleep(apple.pace.look * 3);
                    break;
                }
                // One "no" doesn't keep the rest from being done.
                Err(Trouble::Refused(e)) => {
                    refused.insert(write.name());
                    say(&format!("refused {}: {e}", write.name()));
                }
                Err(e) => return Err(e),
            }
        }
    }
}

fn make(apple: &Apple<'_>, act: &Act, bound: &Bound<'_>) -> Result<(), Trouble> {
    match (act, bound) {
        (Act::Send { method, path, body }, _) => apple.write(method, path, body).map(drop),
        (Act::Upload { media, library, reserved }, Bound::Planned(_, own)) => {
            upload(apple, (media, own), library, reserved.as_ref())
        }
        (Act::Upload { .. }, Bound::Seen(..)) => {
            Err(Trouble::OutOfBounds("no file belongs to these changes".to_owned()))
        }
    }
}

fn upload(
    apple: &Apple<'_>,
    (media, own): (&Media, &Own<'_>),
    library: &str,
    reserved: Option<&Value>,
) -> Result<(), Trouble> {
    let kind = if media.picture.is_some() { "appAssetLibraryImages" } else { "appAssetLibraryVideos" };
    let place = match reserved {
        Some(place) => place.clone(),
        None => {
            let body = json!({ "data": {
                "type": kind,
                "attributes": {
                    "category": "APP_SCREENSHOTS_AND_PREVIEWS",
                    "fileName": media.path.file_name().map(|n| n.to_string_lossy()),
                    "fileSize": media.size,
                    "referenceName": media.mark
                },
                "relationships": { "assetLibrary": { "data": { "type": "appAssetLibraries", "id": library } } }
            } });
            apple.write("POST", &format!("/v1/{kind}"), &body)?["data"].take()
        }
    };
    send_parts(apple, (media, own), &place["attributes"]["uploadOperations"])?;
    let id = &place["id"];
    let body = json!({ "data": { "type": kind, "id": id, "attributes": { "uploaded": true } } });
    apple.write("PATCH", &format!("/v1/{kind}/{}", id.as_str().unwrap_or("")), &body).map(drop)
}

/// Sends a file in the parts Apple asked for.
pub(crate) fn send_parts(
    apple: &Apple<'_>,
    (media, own): (&Media, &Own<'_>),
    parts: &Value,
) -> Result<(), Trouble> {
    let parts = parts.as_array().filter(|p| !p.is_empty());
    let parts = parts.ok_or_else(|| Trouble::Failed("Apple didn't say where to send the file".to_owned()))?;
    for part in parts {
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let headers = part["requestHeaders"].as_array().into_iter().flatten();
        let headers = headers.map(|h| (text(&h["name"]), text(&h["value"]))).collect();
        let (offset, length) = (part["offset"].as_u64().unwrap_or(0), part["length"].as_u64().unwrap_or(0));
        let body = own.part(media, offset, length)?;
        apple.put(&text(&part["method"]), &text(&part["url"]), headers, body)?;
    }
    Ok(())
}
