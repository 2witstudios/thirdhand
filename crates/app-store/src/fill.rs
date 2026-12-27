//! Closes the gap between Apple and the brief: look, write what differs, look again, until nothing differs.
//!
//! After a lost connection it looks before anything else. So a write that arrived is found, and never repeated.

use std::collections::{BTreeMap, BTreeSet};
use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::brief::Brief;
use crate::check::Media;
use crate::kept::{self, Kept};
use crate::look::{Ready, look};
use crate::own::Own;
use crate::person::{self, Yes};
use crate::plan::{Act, Change, Plan, Write};
use crate::trouble::Trouble;
use crate::wire::Body;

/// How many writes may get lost before we call the connection bad.
const LOST: u32 = 5;
/// How often to look for something Apple is working on, more and more slowly: about ten minutes in all.
const LOOKS: u32 = 30;
/// How often to look for a lost write, with nothing else to do, before it counts as never arrived.
const MISSING: u32 = 6;

/// Fills in the version. Returns the last look, which says what is still open.
pub(crate) fn fill(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    (yes, kept, now): (Yes<'_>, &Kept<'_>, u64),
    say: &mut dyn FnMut(&str),
) -> Result<Plan, Trouble> {
    until_same(apple, &mut || look(apple, app, ready), Bound::Fills(yes, &ready.brief, kept, now), say)
}

/// What may be written.
pub(crate) enum Bound<'a> {
    /// Only these changes, word for word, which the person has seen.
    Seen(&'a BTreeSet<String>),
    /// Whatever differs. What it replaces is kept. If the person can be asked, they are, before a write that reaches
    /// people, can't be undone, or replaces what somebody else did.
    Fills(Yes<'a>, &'a Brief, &'a Kept<'a>, u64),
}

/// Looks, writes what differs, and looks again until nothing does.
pub(crate) fn until_same(
    apple: &Apple<'_>,
    look: &mut dyn FnMut() -> Result<Plan, Trouble>,
    bound: Bound<'_>,
    say: &mut dyn FnMut(&str),
) -> Result<Plan, Trouble> {
    // The changes Apple accepted, the writes it refused, and those that got lost.
    let (mut accepted, mut refused) = (BTreeSet::<String>::new(), BTreeSet::<String>::new());
    let mut missing: BTreeMap<String, (u32, Write)> = BTreeMap::new();
    // Those that arrived although their answer got lost, and those that never showed.
    let (mut arrived, mut perhaps) = (BTreeSet::<String>::new(), BTreeSet::<String>::new());
    let (mut lost, mut looks) = (0, 0);
    // The changes the person said yes to, whether this run made the version, and how much it replaced.
    let (mut agreed, mut fresh, mut replaced) = (BTreeSet::<String>::new(), false, 0);
    loop {
        // Whatever ends this while a write is missing, that write may have arrived.
        let plan = look().map_err(|e| match missing.keys().next() {
            Some(name) => Trouble::Unknown(format!("{name}. After that: {e}")),
            None => e,
        })?;
        let open: Vec<&Write> = plan.writes.iter().filter(|w| !refused.contains(&w.name())).collect();
        let settled = open.is_empty() && !plan.waiting.iter().any(|w| w.soon);
        // While a write is missing nothing else is sent: the others may need it.
        let waits = |name: &String| open.iter().any(|w| w.name() == *name);
        let over = missing.extract_if(.., |name, (n, _)| *n == 0 || !waits(name));
        for (name, (_, write)) in over.collect::<Vec<_>>() {
            if waits(&name) {
                perhaps.insert(name);
                continue;
            }
            fresh |= makes_the_version(&write);
            arrived.extend(write.changes.iter().map(|c| c.what.clone()));
            if let Bound::Fills(_, _, kept, _) = bound {
                let shows = |c: &&Change| plan.same.contains(&c.what) || c.what.contains(": ");
                kept.own(write.changes.iter().filter(shows))?;
            }
        }
        if let Bound::Fills(_, _, kept, _) = bound {
            let ours = |c: &&Change| {
                let mut slot = accepted.union(&arrived).filter(|a| a.contains(": "));
                slot.any(|a| kept::field(a) == kept::field(&c.what))
            };
            kept.own(plan.orders.iter().filter(ours))?;
        }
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
            missing.values_mut().for_each(|(n, _)| *n = n.saturating_sub(1));
            sleep(apple.pace.look * (1 + looks / 5));
            continue;
        }
        match bound {
            Bound::Seen(seen) => {
                let mut all = now.iter().flat_map(|w| &w.changes);
                if let Some(new) = all.find(|c| !seen.contains(&c.exact())) {
                    return Err(Trouble::OutOfBounds(format!("a change the person hasn't seen: {new}")));
                }
            }
            Bound::Fills(Yes::Person(person), brief, kept, _) => {
                let mut open = person::about(brief, &now, &plan.later, kept, fresh);
                // One without changes is about the app as a whole, and comes once.
                open.retain(|_, all| all.is_empty() || !all.iter().all(|c| agreed.contains(&c.exact())));
                if !open.is_empty() {
                    let sent: BTreeSet<&String> = accepted.union(&arrived).collect();
                    person
                        .agrees(&open.keys().cloned().collect::<Vec<_>>())
                        .map_err(|e| after(e, &sent, &perhaps))?;
                    agreed.extend(open.values().flatten().map(|c| c.exact()));
                    if now.iter().any(|w| kept::fills(w)) {
                        kept.know_app()?;
                    }
                    // That took a while: only what still differs in the same way is written.
                    continue;
                }
            }
            Bound::Fills(Yes::Code(_), _, kept, _) => {
                if now.iter().any(|w| kept::fills(w)) {
                    kept.know_app()?;
                }
            }
        }
        for write in now {
            if let Bound::Fills(_, _, kept, now) = bound {
                let count = kept.note(write, now)?;
                if replaced == 0 && count > 0 {
                    say(&format!("kept    what was there before, in {} beside the brief", kept.name()));
                }
                replaced += count;
            }
            match make(apple, &write.act) {
                Ok(()) => {
                    fresh |= makes_the_version(write);
                    perhaps.remove(&write.name());
                    if let Bound::Fills(_, _, kept, _) = bound {
                        kept.own(write.changes.iter())?;
                    }
                    accepted.extend(write.changes.iter().map(|c| c.what.clone()));
                    write.changes.iter().for_each(|c| say(&format!("wrote   {c}")));
                }
                Err(Trouble::Unknown(e)) if lost < LOST => {
                    lost += 1;
                    missing.insert(write.name(), (MISSING, write.clone()));
                    say(&format!("lost    {}: {e}. Looking at what Apple has", write.name()));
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

/// A no says what was sent before it: a yes to one question isn't undone by a no to the next.
fn after(no: Trouble, sent: &BTreeSet<&String>, perhaps: &BTreeSet<String>) -> Trouble {
    let Trouble::Person(no) = no else { return no };
    let list =
        |all: &mut dyn Iterator<Item = &String>| all.map(String::as_str).collect::<Vec<_>>().join(", ");
    let sent = match list(&mut sent.iter().copied()) {
        none if none.is_empty() && perhaps.is_empty() => " Nothing was sent before that.".to_owned(),
        none if none.is_empty() => String::new(),
        sent => format!(" Sent before that, and still there: {sent}"),
    };
    let lost = match list(&mut perhaps.iter()) {
        none if none.is_empty() => String::new(),
        lost => format!(" Sent, and nobody knows whether it arrived: {lost}"),
    };
    Trouble::Person(format!("{no}{sent}{lost}"))
}

fn makes_the_version(write: &Write) -> bool {
    matches!(&write.act, Act::Send { path, .. } if path == "/v1/appStoreVersions")
}

fn make(apple: &Apple<'_>, act: &Act) -> Result<(), Trouble> {
    match act {
        Act::Send { method, path, body } => apple.write(method, path, body).map(drop),
        Act::Upload { media, library, reserved } => upload(apple, media, library, reserved.as_ref()),
    }
}

fn upload(apple: &Apple<'_>, media: &Media, library: &str, reserved: Option<&Value>) -> Result<(), Trouble> {
    let own = Own::of(media)?;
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
    send_parts(apple, &own.media, &place["attributes"]["uploadOperations"])?;
    let id = &place["id"];
    let body = json!({ "data": { "type": kind, "id": id, "attributes": { "uploaded": true } } });
    apple.write("PATCH", &format!("/v1/{kind}/{}", id.as_str().unwrap_or("")), &body).map(drop)
}

/// Sends a file in the parts Apple asked for.
pub(crate) fn send_parts(apple: &Apple<'_>, media: &Media, parts: &Value) -> Result<(), Trouble> {
    let parts = parts.as_array().filter(|p| !p.is_empty());
    let parts = parts.ok_or_else(|| Trouble::Failed("Apple didn't say where to send the file".to_owned()))?;
    for part in parts {
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let headers = part["requestHeaders"].as_array().into_iter().flatten();
        let headers = headers.map(|h| (text(&h["name"]), text(&h["value"]))).collect();
        let (offset, length) = (part["offset"].as_u64().unwrap_or(0), part["length"].as_u64().unwrap_or(0));
        let body = Body::Part { file: media.path.clone(), offset, length };
        apple.put(&text(&part["method"]), &text(&part["url"]), headers, body)?;
    }
    Ok(())
}
