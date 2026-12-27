//! Pictures and videos: each once in the app's asset library, then in its slot, in the brief's order.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::check::Media;
use crate::look::{Ready, id};
use crate::plan::{Act, Change, Plan, Waiting, Write, link};
use crate::told::UPLOAD;
use crate::trouble::Trouble;

/// Screenshots or previews: how the brief and Apple name them.
struct Kind {
    ours: &'static str,
    placement: &'static str,
    /// The library's list, and the relationship from a placement.
    list: &'static str,
    one: &'static str,
    specs: &'static str,
}

const KINDS: [Kind; 2] = [
    Kind {
        ours: "screenshots",
        placement: "APP_SCREENSHOT",
        list: "images",
        one: "image",
        specs: "imageSpecs",
    },
    Kind { ours: "previews", placement: "APP_PREVIEW", list: "videos", one: "video", specs: "videoSpecs" },
];

type Slots = BTreeMap<String, Vec<String>>;

/// Compares the slots of every language that Apple has already.
pub(crate) fn look(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    there: &[Value],
    plan: &mut Plan,
) -> Result<(), Trouble> {
    for kind in &KINDS {
        let mut wanted: Vec<(&str, &Slots)> = Vec::new();
        for (code, language) in &ready.brief.language {
            let slots = if kind.ours == "previews" { &language.previews } else { &language.screenshots };
            wanted.extend(slots.as_ref().map(|s| (code.as_str(), s)));
        }
        if wanted.is_empty() {
            continue;
        }
        let names: BTreeSet<&String> = wanted.iter().flat_map(|(_, s)| s.values().flatten()).collect();
        let media: BTreeMap<&str, &Media> =
            names.iter().filter_map(|n| Some((n.as_str(), ready.files.get(n.as_str())?))).collect();
        if !media.is_empty() && !fits(apple, kind, &wanted, &media, plan)? {
            continue;
        }
        let assets = library(apple, app, kind, &media, plan)?;
        for (code, slots) in wanted {
            if let Some(locale) = there.iter().find(|l| l["attributes"]["locale"] == code) {
                place(apple, kind, (code, locale), slots, (&media, &assets), ready, plan)?;
            } else {
                // The language comes first.
                plan.slots.extend(slots.iter().map(|(slot, names)| Change {
                    what: format!("{code} {} {slot}", kind.ours),
                    have: json!([]),
                    want: json!(names),
                }));
            }
        }
    }
    Ok(())
}

/// Whether Apple's own list has these slots, and takes files of this size in them.
fn fits(
    apple: &Apple<'_>,
    kind: &Kind,
    wanted: &[(&str, &Slots)],
    media: &BTreeMap<&str, &Media>,
    plan: &mut Plan,
) -> Result<bool, Trouble> {
    let data = apple.read("/v1/appAssetLibraryRefData")?;
    let all = &data[0]["attributes"];
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let types = list(&all["placementTypes"]);
    let maps =
        types.iter().find(|t| t["placementTypeId"] == kind.placement).map(|t| list(&t["specMappings"]));
    let maps = maps.unwrap_or_default();
    let mut good = true;
    let mut ask = |question: String| {
        if !plan.questions.contains(&question) {
            plan.questions.push(question);
        }
        good = false;
    };
    for (slot, names) in wanted.iter().flat_map(|(_, s)| s.iter()) {
        let Some(map) = maps.iter().find(|m| m["placementGroupId"] == slot.as_str()) else {
            let known: Vec<&str> = maps.iter().filter_map(|m| m["placementGroupId"].as_str()).collect();
            ask(format!("Apple has no slot {slot} for {}. There are: {}", kind.ours, known.join(", ")));
            continue;
        };
        let ids = list(&map["specs"]);
        let specs: Vec<Value> =
            list(&all[kind.specs]).into_iter().filter(|s| ids.contains(&s["specId"])).collect();
        for name in names {
            let Some(p) = media.get(name.as_str()).and_then(|m| m.picture) else { continue };
            let within = |s: &Value, side: &str, n: u32| {
                let d = &s["dimensions"];
                (d[format!("min{side}")].as_u64()..=d[format!("max{side}")].as_u64())
                    .contains(&Some(n.into()))
            };
            if !specs.iter().any(|s| within(s, "Width", p.width) && within(s, "Height", p.height)) {
                let sizes = specs.iter().map(|s| &s["dimensions"]);
                let sizes: Vec<String> =
                    sizes.map(|d| format!("{}×{}", d["minWidth"], d["minHeight"])).collect();
                let sizes = sizes.join(", ");
                ask(format!("{name} is {}×{}, and {slot} takes only: {sizes}", p.width, p.height));
            }
        }
    }
    Ok(good)
}

/// Finds each file in the app's library by its mark, and plans to upload the others. Returns the finished ones.
fn library(
    apple: &Apple<'_>,
    app: &Value,
    kind: &Kind,
    media: &BTreeMap<&str, &Media>,
    plan: &mut Plan,
) -> Result<BTreeMap<String, Value>, Trouble> {
    let mut finished = BTreeMap::new();
    let marks: BTreeSet<&str> = media.values().map(|m| m.mark.as_str()).collect();
    if marks.is_empty() {
        return Ok(finished);
    }
    let library = apple.read(&format!("/v1/apps/{}/assetLibrary", id(app)))?;
    let marks: Vec<&str> = marks.into_iter().collect();
    let path = format!("/v1/appAssetLibraries/{}/{}?filter[referenceName]=", id(&library), kind.list);
    let mut there = Vec::new();
    for some in marks.chunks(50) {
        there.extend(apple.list(&format!("{path}{}", some.join(",")))?);
    }
    let rank = |a: &Value| match a["attributes"]["state"].as_str().unwrap_or("") {
        "AWAITING_UPLOAD" => 1,
        "UPLOAD_COMPLETE" => 2,
        "FAILED" | "REJECTED" | "ARCHIVED" => 0,
        _ => 3,
    };
    let mut seen = BTreeSet::new();
    for (name, file) in media {
        if !seen.insert(&file.mark) {
            continue;
        }
        let same = there.iter().filter(|a| a["attributes"]["referenceName"] == file.mark.as_str());
        let best = same.max_by_key(|a| rank(a));
        match best.map(|a| (rank(a), a)) {
            Some((3, asset)) => {
                finished.insert(file.mark.clone(), asset.clone());
            }
            Some((2, _)) => plan.waiting.push(Waiting { what: format!("{name}: Apple is working on it"), soon: true }),
            Some((0, asset)) => plan.questions.push(format!(
                "{name}: the asset library has this file as {}: {}. Change the file, or let the person delete it there",
                asset["attributes"]["state"], asset["attributes"]["stateDetails"]
            )),
            other => {
                let act = Act::Upload {
                    media: (*file).clone(),
                    library: id(&library).to_owned(),
                    reserved: other.map(|(_, a)| a.clone()),
                };
                plan.writes.push(Write::one(format!("{UPLOAD}{name}"), Value::Null, json!("in the library"), act));
            }
        }
    }
    Ok(finished)
}

/// Compares the slots of one language with the brief, once their files are ready.
fn place(
    apple: &Apple<'_>,
    kind: &Kind,
    (code, locale): (&str, &Value),
    slots: &Slots,
    (media, assets): (&BTreeMap<&str, &Media>, &BTreeMap<String, Value>),
    ready: &Ready,
    plan: &mut Plan,
) -> Result<(), Trouble> {
    let (there, with) = apple.list_with(&format!(
        "/v1/appStoreVersionLocalizations/{}/placements?filter[placementType]={}&sort=placementGroupPosition&include={}",
        id(locale),
        kind.placement,
        kind.one
    ))?;
    let slot_of = |p: &Value| p["attributes"]["placementGroup"].as_str().unwrap_or("").to_owned();
    let others: BTreeSet<String> = there.iter().map(slot_of).filter(|s| !slots.contains_key(s)).collect();
    if !others.is_empty() && !ready.brief.leaves("other_slots") {
        let others = others.into_iter().collect::<Vec<_>>().join(", ");
        plan.questions.push(format!(
            "{code} has {} also in {others}, which the brief doesn't mention. Give an empty list to take them out, \
             or add \"other_slots\" to leave",
            kind.ours
        ));
    }
    for (slot, names) in slots {
        let what = format!("{code} {} {slot}", kind.ours);
        let marks = names.iter().filter_map(|n| media.get(n.as_str()));
        let want: Vec<Option<&Value>> = marks.map(|m| assets.get(&m.mark)).collect();
        let have: Vec<&Value> = there.iter().filter(|p| slot_of(p) == *slot).collect();
        let asset = |p: &Value| p["relationships"][kind.one]["data"]["id"].clone();
        let gone = |p: &Value| Change {
            what: format!("{what}: placement {}", id(p)),
            have: json!(shown(&asset(p), &with)),
            want: Value::Null,
        };
        let ids: Vec<Option<&Value>> = want.iter().map(|w| w.map(|a| &a["id"])).collect();
        if have.iter().map(|p| asset(p)).collect::<Vec<_>>().iter().map(Some).ne(ids.iter().copied()) {
            let will = names.iter().zip(&ids).map(|(name, id)| match id {
                Some(id) => shown(id, want.iter().copied().flatten()),
                None => name.clone(),
            });
            plan.slots.push(Change {
                what: what.clone(),
                have: json!(have.iter().map(|p| shown(&asset(p), &with)).collect::<Vec<_>>()),
                want: json!(will.collect::<Vec<_>>()),
            });
        }
        if want.iter().any(Option::is_none) {
            // Its files come first. What is in the slot stays until they are ready.
            let stays = |p: &&&Value| want.iter().flatten().any(|a| a["id"] == asset(p));
            plan.later.extend(have.iter().filter(|p| !stays(p)).map(|p| gone(p)));
            continue;
        }
        let want: Vec<&Value> = want.into_iter().flatten().collect();
        let order: Vec<Value> = want.iter().map(|a| a["id"].clone()).collect();
        if have.iter().map(|p| asset(p)).collect::<Vec<_>>() == order {
            plan.same.push(format!("{what}: {} in order", names.len()));
            continue;
        }
        let mut kept: Vec<&Value> = Vec::new();
        for p in have {
            if order.contains(&asset(p)) && !kept.iter().any(|k| asset(k) == asset(p)) {
                kept.push(p);
                continue;
            }
            let act = Act::send("DELETE", format!("/v1/appAssetLibraryPlacements/{}", id(p)), Value::Null);
            plan.writes.push(Write { changes: vec![gone(p)], act });
        }
        for (name, asset_) in names.iter().zip(&want) {
            if !kept.iter().any(|k| asset(k) == asset_["id"]) {
                let body = placement(kind, slot, asset_, locale);
                let act = Act::send("POST", "/v1/appAssetLibraryPlacements".to_owned(), body);
                plan.writes.push(Write::one(
                    format!("{what}: {name}"),
                    Value::Null,
                    json!(shown(&asset_["id"], want.iter().copied())),
                    act,
                ));
            }
        }
        let now: Vec<Value> = kept.iter().map(|k| asset(k)).collect();
        if kept.len() == want.len() && now != order {
            let sorted: Vec<Value> =
                order.iter().filter_map(|a| kept.iter().find(|k| asset(k) == *a).map(|k| link(k))).collect();
            let mut data = json!({ "type": "appAssetLibraryPlacementOrderingRequests" });
            data["attributes"] = json!({ "placementGroup": slot });
            data["relationships"] = json!({
                "orderedPlacements": { "data": sorted },
                "appStoreVersionLocalization": { "data": link(locale) }
            });
            let path = "/v1/appAssetLibraryPlacementOrderingRequests".to_owned();
            let act = Act::send("POST", path, json!({ "data": data }));
            let in_order = |all: &mut dyn Iterator<Item = &Value>| {
                json!(all.map(|a| shown(a, &with)).collect::<Vec<_>>())
            };
            let (was, will) = (in_order(&mut now.iter()), in_order(&mut order.iter()));
            plan.writes.push(Write::one(format!("{what}: order"), was, will, act));
        }
    }
    Ok(())
}

/// A picture's file name and id, by which it is found again in the app's library. It stays there when it is taken out.
fn shown<'a>(asset: &Value, among: impl IntoIterator<Item = &'a Value>) -> String {
    let there = among.into_iter().find(|a| a["id"] == *asset);
    let name = there.and_then(|a| a["attributes"]["fileName"].as_str()).unwrap_or("a picture");
    format!("{name} ({})", asset.as_str().unwrap_or(""))
}

fn placement(kind: &Kind, slot: &str, asset: &Value, locale: &Value) -> Value {
    json!({ "data": {
        "type": "appAssetLibraryPlacements",
        "attributes": { "placementType": kind.placement, "placementGroup": slot },
        "relationships": {
            kind.one: { "data": link(asset) },
            "appStoreVersionLocalization": { "data": link(locale) }
        }
    } })
}
