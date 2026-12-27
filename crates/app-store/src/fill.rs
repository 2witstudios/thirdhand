//! Closes the gap between Apple and the brief: look, write what differs, look again, until nothing differs.
//!
//! After a lost connection it looks before anything else. So a write that arrived is found, and never repeated.

use std::collections::BTreeSet;
use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::check::Media;
use crate::look::{Ready, look};
use crate::plan::{Act, Plan};
use crate::trouble::Trouble;
use crate::wire::Body;

/// How many writes may get lost before we call the connection bad.
const LOST: u32 = 5;
/// How often to look for something Apple is working on: five minutes at the usual pace.
const LOOKS: u32 = 60;

/// Fills in the version. Returns the last look, which says what is still open.
pub fn fill(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    say: &mut dyn FnMut(&str),
) -> Result<Plan, Trouble> {
    let mut accepted: BTreeSet<String> = BTreeSet::new();
    let (mut lost, mut looks) = (0, 0);
    loop {
        let plan = look(apple, app, ready)?;
        let settled = plan.writes.is_empty() && !plan.waiting.iter().any(|w| w.soon);
        if !plan.questions.is_empty() || settled {
            return Ok(plan);
        }
        // What Apple accepted isn't sent again, even if it doesn't show yet.
        let again = plan.writes.iter().any(|w| accepted.contains(&w.name()));
        if again || plan.writes.is_empty() {
            looks += 1;
            if looks > LOOKS {
                return Ok(plan);
            }
            sleep(apple.pace.look);
            continue;
        }
        for write in &plan.writes {
            match make(apple, &write.act) {
                Ok(()) => {
                    accepted.insert(write.name());
                    write.changes.iter().for_each(|c| say(&format!("wrote   {c}")));
                }
                Err(Trouble::Unknown(e)) if lost < LOST => {
                    lost += 1;
                    say(&format!("lost    {}: {e}. Looking at what Apple has", write.name()));
                    // It may still be on its way.
                    sleep(apple.pace.look * 3);
                    break;
                }
                Err(e) => return Err(e),
            }
        }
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
fn send_parts(apple: &Apple<'_>, media: &Media, parts: &Value) -> Result<(), Trouble> {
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
