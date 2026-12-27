//! Closes the gap between Apple and the brief: look, write what differs, look again, until nothing differs.
//!
//! After a lost connection it looks before anything else. So a write that arrived is found, and never repeated.

use std::collections::{BTreeMap, BTreeSet};
use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::brief::Brief;
use crate::check::Media;
use crate::kept::Kept;
use crate::look::{Ready, look};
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
    (yes, kept, now): (Yes<'_>, &Kept, u64),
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
    Fills(Yes<'a>, &'a Brief, &'a Kept, u64),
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
    let mut missing: BTreeMap<String, u32> = BTreeMap::new();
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
        match bound {
            Bound::Seen(seen) => {
                let mut all = now.iter().flat_map(|w| &w.changes);
                if let Some(new) = all.find(|c| !seen.contains(&c.exact())) {
                    return Err(Trouble::OutOfBounds(format!("a change the person hasn't seen: {new}")));
                }
            }
            Bound::Fills(Yes::Person(person), brief, kept, _) => {
                let changes = |w: &&Write| w.changes.iter().map(Change::exact).collect::<Vec<_>>();
                let mut open = person::about(brief, &now, kept, fresh);
                open.retain(|_, writes| !writes.iter().flat_map(changes).all(|c| agreed.contains(&c)));
                if !open.is_empty() {
                    person
                        .agrees(&open.keys().cloned().collect::<Vec<_>>())
                        .map_err(|e| after(e, &accepted))?;
                    agreed.extend(open.values().flatten().flat_map(changes));
                    // That took a while: only what still differs in the same way is written.
                    continue;
                }
            }
            Bound::Fills(Yes::Code(_), ..) => {}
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
                    fresh |= matches!(&write.act, Act::Send { path, .. } if path == "/v1/appStoreVersions");
                    accepted.extend(write.changes.iter().map(|c| c.what.clone()));
                    write.changes.iter().for_each(|c| say(&format!("wrote   {c}")));
                }
                Err(Trouble::Unknown(e)) if lost < LOST => {
                    lost += 1;
                    missing.insert(write.name(), MISSING);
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
fn after(no: Trouble, accepted: &BTreeSet<String>) -> Trouble {
    match no {
        Trouble::Person(no) if accepted.is_empty() => {
            Trouble::Person(format!("{no} Nothing was sent before that."))
        }
        Trouble::Person(no) => {
            let sent = accepted.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
            Trouble::Person(format!("{no} Sent before that, and still there: {sent}"))
        }
        e => e,
    }
}

fn make(apple: &Apple<'_>, act: &Act) -> Result<(), Trouble> {
    match act {
        Act::Send { method, path, body } => apple.write(method, path, body).map(drop),
        Act::Upload { media, library, reserved } => upload(apple, media, library, reserved.as_ref()),
    }
}

fn upload(apple: &Apple<'_>, media: &Media, library: &str, reserved: Option<&Value>) -> Result<(), Trouble> {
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
    send_parts(apple, media, &place["attributes"]["uploadOperations"])?;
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
