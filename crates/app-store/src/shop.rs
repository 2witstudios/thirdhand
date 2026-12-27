//! Price, countries and content rights. They belong to the app, and on a live app they change the store at once.
//! So they are compared with everything else, but written only by their own command, and only as it named them before.
//!
//! On the command line, a code makes sure that what is changed is what was named. It doesn't show that a person agreed:
//! whoever can run this tool can ask for the code and use it at once. The same goes for `submit`, and for `fill` and
//! `upload`, which need none. `app-store mcp` has a real yes instead: `asking.md`, beside this crate's `Cargo.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::apple::Apple;
use crate::brief::{Brief, Countries, Store};
use crate::fill::{self, Bound};
use crate::live::{Live, live};
use crate::look::id;
use crate::moment::day;
use crate::person::{self, Yes};
use crate::plan::{Act, Change, Plan, Waiting, Want, Write, link};
use crate::stood::{Read, Stood, Was};
use crate::trouble::Trouble;

/// What is open in the brief. Every part is said or left alone.
pub(crate) fn check(brief: &Brief, found: &mut Vec<String>) {
    let none = Store::default();
    let s = brief.store.as_ref().unwrap_or(&none);
    for (part, place, said) in [
        ("price", "store.price", s.price.is_some()),
        ("countries", "store.countries", s.countries.is_some()),
        ("content_rights", "store.third_party_content", s.third_party_content.is_some()),
    ] {
        match (said, brief.leaves(part)) {
            (false, false) => found.push(format!("{place}: what should it be? Or add \"{part}\" to leave")),
            (true, true) => {
                found.push(format!("{place}: the brief gives it and also says to leave it. Which?"))
            }
            _ => {}
        }
    }
    if s.price.as_ref().is_some_and(|p| amount(p).is_none()) {
        found.push("store.price: a number in quotes, such as \"4.99\", or \"0\" for free".to_owned());
    }
    if s.price.is_some() != s.base.is_some() {
        found.push(
            "store.base: the country the price is meant for, such as USA. Apple works out the others"
                .to_owned(),
        );
    }
    let codes =
        |list: &[String]| list.iter().all(|c| c.len() == 3 && c.chars().all(|c| c.is_ascii_uppercase()));
    let fine = s.base.as_ref().is_none_or(|b| codes(std::slice::from_ref(b))) && codes(&s.except);
    let fine = fine
        && match &s.countries {
            Some(Countries::These(list)) => !list.is_empty() && codes(list),
            Some(Countries::Word(word)) => word == "ALL",
            None => true,
        };
    if !fine {
        found.push(
            "store: countries are Apple's three letters, such as USA or DEU, or countries = \"ALL\""
                .to_owned(),
        );
    }
    if !s.except.is_empty() && !matches!(s.countries, Some(Countries::Word(_))) {
        found.push("store.except: only with countries = \"ALL\"".to_owned());
    }
    if s.countries.is_some() != s.new_countries.is_some() {
        found.push(
            "store.new_countries: should the app also go to countries Apple adds later? true or false"
                .to_owned(),
        );
    }
}

/// Compares the three. Changes nothing.
pub(crate) fn look(apple: &Apple<'_>, app: &Value, brief: &Brief) -> Result<Plan, Trouble> {
    let mut plan = Plan::default();
    let Some(store) = &brief.store else { return Ok(plan) };
    if let Some(third) = store.third_party_content {
        let want = if third { "USES_THIRD_PARTY_CONTENT" } else { "DOES_NOT_USE_THIRD_PARTY_CONTENT" };
        // Read again: `app` is from the beginning of the run.
        let path = format!("/v1/apps/{}", id(app));
        let now = apple.read(&path)?;
        let want = Want("content rights".to_owned(), "contentRightsDeclaration", json!(want));
        plan.patch(&now, vec![want], Read::One(path));
    }
    if let (Some(price), Some(base)) = (&store.price, &store.base) {
        prices(apple, app, price, base, &mut plan)?;
    }
    if let Some(countries) = &store.countries {
        available(apple, app, store, countries, &mut plan)?;
    }
    Ok(plan)
}

fn prices(apple: &Apple<'_>, app: &Value, price: &str, base: &str, plan: &mut Plan) -> Result<(), Trouble> {
    let at = format!("/v1/apps/{}/appPriceSchedule?include=baseTerritory", id(app));
    let schedule = apple.read(&at)?;
    let (mut now, mut stood) = (Value::Null, Stood::nothing(at));
    if !schedule.is_null() {
        let path =
            format!("/v1/appPriceSchedules/{}/manualPrices?include=appPricePoint,territory", id(&schedule));
        let (all, with) = apple.list_with(&path)?;
        stood = Stood(Read::List(path), Was::Only(all.iter().map(|p| id(p).to_owned()).collect()));
        let today = day(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs());
        let old = |p: &Value| p["attributes"]["endDate"].as_str().is_some_and(|end| end <= today.as_str());
        let live: Vec<&Value> = all.iter().filter(|p| !old(p)).collect();
        let country =
            |p: &Value| p["relationships"]["territory"]["data"]["id"].as_str().unwrap_or("").to_owned();
        let from = |p: &Value| p["attributes"]["startDate"].as_str().unwrap_or("").to_owned();
        let home = schedule["relationships"]["baseTerritory"]["data"]["id"].as_str().unwrap_or("");
        let said = |p: &Value| {
            let point = &p["relationships"]["appPricePoint"]["data"]["id"];
            let point = with.iter().find(|w| w["type"] == "appPricePoints" && w["id"] == *point);
            let amount = point.and_then(|p| p["attributes"]["customerPrice"].as_str()).unwrap_or("?");
            format!("{amount} in {}", country(p))
        };
        // A price from today on may not have begun: Apple's day isn't ours.
        // One price in the home country and nothing else is all this tool can set, so it is all it may replace.
        let more: Vec<String> = live
            .iter()
            .filter(|p| country(p) != home || from(p) >= today || p["attributes"]["endDate"].is_string())
            .map(|p| {
                format!("{} from {}", said(p), if from(p).is_empty() { "now".to_owned() } else { from(p) })
            })
            .collect();
        if let ([_], [one]) = (&more[..], &live[..])
            && from(one) == today
        {
            plan.questions.push(format!(
                "store.price: Apple has {}, set for today. Whether it has begun can't be told, because Apple's day \
                 isn't ours. Leave the price, or run this again tomorrow",
                said(one)
            ));
            return Ok(());
        }
        if !more.is_empty() {
            plan.questions.push(format!(
                "store.price: Apple has more than one price: {}. Setting a price would delete these. Leave the price \
                 (\"price\" in leave), or let the person change it on App Store Connect, under Pricing and Availability",
                more.join("; ")
            ));
            return Ok(());
        }
        now = live.first().map_or(Value::Null, |p| json!(said(p)));
    }
    let same = now
        .as_str()
        .and_then(|n| n.split_once(" in "))
        .is_some_and(|(have, home)| home == base && amount(have) == amount(price));
    if same {
        plan.same.push(format!("price: {price} in {base}"));
        return Ok(());
    }
    let points = apple.list(&format!("/v1/apps/{}/appPricePoints?filter[territory]={base}", id(app)))?;
    let of = |p: &Value| p["attributes"]["customerPrice"].as_str().and_then(amount);
    let Some(point) = points.iter().find(|p| of(p) == amount(price)) else {
        let want = amount(price).unwrap_or(0);
        let mut near: Vec<u64> = points.iter().filter_map(of).collect();
        near.sort_by_key(|p| p.abs_diff(want));
        near.truncate(3);
        near.sort_unstable();
        let near: Vec<String> = near.iter().map(|n| format!("{}.{:02}", n / 100, n % 100)).collect();
        plan.questions
            .push(format!("store.price: Apple has no price {price} in {base}. Nearest: {}", near.join(", ")));
        return Ok(());
    };
    let new = "${price}";
    let body = json!({
        "data": { "type": "appPriceSchedules", "relationships": {
            "app": { "data": link(app) },
            "baseTerritory": { "data": { "type": "territories", "id": base } },
            "manualPrices": { "data": [{ "type": "appPrices", "id": new }] }
        } },
        "included": [{ "type": "appPrices", "id": new, "attributes": { "startDate": null, "endDate": null },
            "relationships": { "appPricePoint": { "data": link(point) } } }]
    });
    let act = Act::send("POST", "/v1/appPriceSchedules".to_owned(), body);
    let want = format!("{price} in {base}, and what Apple makes of that elsewhere");
    let of = schedule["id"].as_str().map(str::to_owned);
    let change = Change { what: "price".to_owned(), of, have: now, want: json!(want) };
    plan.writes.push(Write::one(change, act, Some(stood)));
    Ok(())
}

fn available(
    apple: &Apple<'_>,
    app: &Value,
    store: &Store,
    countries: &Countries,
    plan: &mut Plan,
) -> Result<(), Trouble> {
    let all: BTreeSet<String> = apple.list("/v1/territories")?.iter().map(|t| id(t).to_owned()).collect();
    let unknown = |list: &[String]| list.iter().filter(|c| !all.contains(*c)).cloned().collect::<Vec<_>>();
    let (want, wrong): (BTreeSet<String>, Vec<String>) = match countries {
        Countries::These(list) => (list.iter().cloned().collect(), unknown(list)),
        Countries::Word(_) => {
            (all.iter().filter(|c| !store.except.contains(c)).cloned().collect(), unknown(&store.except))
        }
    };
    if !wrong.is_empty() {
        plan.questions.push(format!(
            "store: Apple has no country {}. It has {}",
            wrong.join(", "),
            join(&all)
        ));
        return Ok(());
    }
    let new = store.new_countries.unwrap_or(false);
    let at = format!("/v1/apps/{}/appAvailabilityV2", id(app));
    let now = apple.read(&at)?;
    if now.is_null() {
        let entry = |c: &String| json!({ "type": "territoryAvailabilities", "id": format!("${{{c}}}") });
        let included = all.iter().map(|c| {
            let mut one = entry(c);
            one["attributes"] = json!({ "available": want.contains(c) });
            one["relationships"] = json!({ "territory": { "data": { "type": "territories", "id": c } } });
            one
        });
        let body = json!({
            "data": { "type": "appAvailabilities", "attributes": { "availableInNewTerritories": new },
                "relationships": { "app": { "data": link(app) },
                    "territoryAvailabilities": { "data": all.iter().map(entry).collect::<Vec<_>>() } } },
            "included": included.collect::<Vec<_>>()
        });
        let act = Act::send("POST", "/v2/appAvailabilities".to_owned(), body);
        let change = |what: &str, want| Change { what: what.to_owned(), of: None, have: Value::Null, want };
        let changes =
            vec![change("countries", json!(want)), change("countries Apple adds later", json!(new))];
        plan.writes.push(Write { changes, act, stood: Some(Stood::nothing(at)) });
        return Ok(());
    }
    if now["attributes"]["availableInNewTerritories"] == new {
        plan.same.push("countries Apple adds later".to_owned());
    } else {
        plan.questions.push(format!(
            "store.new_countries: Apple has {} and the brief says {new}. The API can't change that: the person does, \
             on App Store Connect under Pricing and Availability",
            now["attributes"]["availableInNewTerritories"]
        ));
    }
    let at = format!("/v2/appAvailabilities/{}/territoryAvailabilities?include=territory", id(&now));
    let entries = apple.list(&at)?;
    let by: BTreeMap<&str, &Value> = entries
        .iter()
        .filter_map(|e| Some((e["relationships"]["territory"]["data"]["id"].as_str()?, e)))
        .collect();
    let mut same = 0;
    for country in &all {
        let wanted = want.contains(country);
        let Some(entry) = by.get(country.as_str()) else {
            if wanted {
                // Right after they were set, not all of them show.
                let what = format!("country {country}: Apple shows nothing about it for this app");
                plan.waiting.push(Waiting { what, soon: true });
            }
            continue;
        };
        let about = &entry["attributes"];
        if about["preOrderEnabled"] == true {
            plan.questions.push(format!(
                "store.countries: {country} has a pre-order. Leave the countries, or let the person end it"
            ));
        } else if about["available"] == wanted {
            let why = if wanted { stopped(about) } else { Vec::new() };
            if why.is_empty() {
                same += 1;
            } else {
                let what = format!(
                    "country {country}: chosen, but Apple doesn't offer the app there: {}. The person mends that on \
                     App Store Connect, or takes the country out",
                    why.join(", ")
                );
                plan.waiting.push(Waiting { what, soon: false });
            }
        } else {
            let want = Want(format!("country {country}"), "available", json!(wanted));
            plan.patch(entry, vec![want], Read::List(at.clone()));
        }
    }
    if same > 0 {
        plan.same.push(format!("countries: {same}"));
    }
    Ok(())
}

/// Why Apple doesn't offer the app in a country that is chosen. Words we don't know count as a reason.
fn stopped(about: &Value) -> Vec<&str> {
    let all = about["contentStatuses"].as_array().into_iter().flatten().filter_map(Value::as_str);
    all.filter(|s| !s.starts_with("AVAILABLE") && !["PROCESSING_TO_AVAILABLE"].contains(s)).collect()
}

fn join(all: &BTreeSet<String>) -> String {
    all.iter().cloned().collect::<Vec<_>>().join(", ")
}

/// Stands for exactly these lines, in this order.
pub(crate) fn code(lines: impl Iterator<Item = String>) -> String {
    let mut hash = Sha256::new();
    // Their lengths too, so that no two lists come to the same.
    lines.for_each(|l| hash.update(format!("{} {l}\n", l.len())));
    hash.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// Names each change with a code for exactly these, which comes last. With that code, makes them.
pub(crate) fn store(
    apple: &Apple<'_>,
    app: &Value,
    brief: &Brief,
    yes: Yes<'_>,
    say: &mut dyn FnMut(&str),
) -> Result<(Plan, String), Trouble> {
    let plan = look(apple, app, brief)?;
    if !plan.questions.is_empty() || plan.writes.is_empty() {
        return Ok((plan, String::new()));
    }
    let named: BTreeSet<String> =
        plan.writes.iter().flat_map(|w| &w.changes).map(|c| c.to_string()).collect();
    let seen = plan.writes.iter().flat_map(|w| &w.changes).map(Change::exact).collect();
    if let Yes::Person(person) = yes {
        let live_now = live(apple, app)?;
        let when = match live_now {
            Live::Yes => "It is on the App Store: this reaches people at once, without a review.",
            Live::No => "It isn't on the App Store yet.",
            Live::Perhaps => {
                "It is on its way to the App Store or there already, so this can reach people at once, without a review."
            }
        };
        person.agrees(&person::store(app, brief, &plan, when))?;
        if live(apple, app)? != live_now {
            return Err(Trouble::Failed(
                "Whether the app is on the App Store changed while the person was asked. Nothing was changed. Run \
                 this again: it asks anew"
                    .to_owned(),
            ));
        }
    }
    let whose = format!("{} {}", brief.app.bundle_id, id(app));
    let ours = self::code([whose].into_iter().chain(named.iter().cloned()));
    if let Yes::Code(code) = yes
        && code != Some(&ours)
    {
        if code.is_some() {
            say(
                "The code is for other changes than there are now. Nothing was changed. Show the person these:",
            );
        }
        if live(apple, app)? != Live::No {
            say("This app is on the App Store. These changes reach people at once, without a review:");
        }
        return Ok((
            plan,
            format!("code    {ours}   After the person's yes: app-store store <brief.toml> {ours}"),
        ));
    }
    apple.may_change_store();
    // The yes was for these and nothing else.
    let plan = fill::until_same(apple, &mut || look(apple, app, brief), &Bound::Seen(&seen), say)?;
    Ok((plan, String::new()))
}

/// An amount in hundredths. Some currencies have none, and 5 is 5.00.
fn amount(text: &str) -> Option<u64> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |s: &str| !s.is_empty() && s.len() <= 9 && s.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || !digits(part) || part.trim_end_matches('0').len() > 2 {
        return None;
    }
    let part = format!("{:0<2}", part.trim_end_matches('0'));
    Some(whole.parse::<u64>().ok()? * 100 + part.parse::<u64>().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_in_every_spelling() {
        for (text, is) in [
            ("0", 0),
            ("0.0", 0),
            ("4.99", 499),
            ("4.990", 499),
            ("5", 500),
            ("5.5", 550),
            ("600.00", 60_000),
        ] {
            assert_eq!(amount(text), Some(is), "{text}");
        }
        for text in ["", "free", "4,99", "-1", ".99", "4.", "4.999", "$5"] {
            assert_eq!(amount(text), None, "{text}");
        }
    }
}
