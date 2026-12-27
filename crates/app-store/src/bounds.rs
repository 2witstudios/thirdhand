//! What this tool may touch. A team key reaches every app of the account, so the limit is here.
//!
//! Two rules, at the one place every request passes. The request has to be one of `ALLOWED`. And every id in it
//! has to be known: read from Apple under the one app the brief names, or made there by us.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::trouble::Trouble;

/// Every request there is. `*` is an id.
const ALLOWED: &[&str] = &[
    "GET /v1/apps",
    "GET /v1/apps/*/appInfos",
    "GET /v1/apps/*/appStoreVersions",
    "GET /v1/apps/*/assetLibrary",
    "GET /v1/apps/*/betaGroups",
    "GET /v1/builds",
    "GET /v1/apps/*",
    "GET /v1/apps/*/appPriceSchedule",
    "GET /v1/apps/*/appPricePoints",
    "GET /v1/apps/*/appAvailabilityV2",
    "GET /v1/appPriceSchedules/*/manualPrices",
    "GET /v2/appAvailabilities/*/territoryAvailabilities",
    "GET /v1/territories",
    "GET /v1/apps/*/buildUploads",
    "GET /v1/buildUploads/*/buildUploadFiles",
    "GET /v1/appAssetLibraryRefData",
    "GET /v1/appInfos/*/appInfoLocalizations",
    "GET /v1/appInfos/*/ageRatingDeclaration",
    "GET /v1/appStoreVersions/*/appStoreVersionLocalizations",
    "GET /v1/appStoreVersions/*/appStoreReviewDetail",
    "GET /v1/appStoreVersions/*/appStoreVersionPhasedRelease",
    "GET /v1/appStoreVersions/*/build",
    "GET /v1/appStoreVersionLocalizations/*/placements",
    "GET /v1/appAssetLibraries/*/images",
    "GET /v1/appAssetLibraries/*/videos",
    "GET /v1/betaGroups/*/relationships/builds",
    "GET /v1/apps/*/reviewSubmissions",
    "GET /v1/reviewSubmissions/*/items",
    "POST /v1/appStoreVersions",
    "POST /v1/appStoreVersionLocalizations",
    "POST /v1/appInfoLocalizations",
    "POST /v1/appStoreReviewDetails",
    "POST /v1/appStoreVersionPhasedReleases",
    "POST /v1/appAssetLibraryImages",
    "POST /v1/appAssetLibraryVideos",
    "POST /v1/appAssetLibraryPlacements",
    "POST /v1/appAssetLibraryPlacementOrderingRequests",
    "POST /v1/buildUploads",
    "POST /v1/buildUploadFiles",
    "PATCH /v1/buildUploadFiles/*",
    "POST /v1/betaGroups/*/relationships/builds",
    "PATCH /v1/appInfos/*",
    "PATCH /v1/appInfoLocalizations/*",
    "PATCH /v1/ageRatingDeclarations/*",
    "PATCH /v1/appStoreVersions/*",
    "PATCH /v1/appStoreVersionLocalizations/*",
    "PATCH /v1/appStoreReviewDetails/*",
    "PATCH /v1/builds/*",
    "PATCH /v1/appAssetLibraryImages/*",
    "PATCH /v1/appAssetLibraryVideos/*",
    "DELETE /v1/appAssetLibraryPlacements/*",
    "DELETE /v1/appStoreVersionPhasedReleases/*",
];

/// What changes the store at once. Refused unless it was opened, which only one command does.
pub(crate) const STORE: &[&str] = &[
    "PATCH /v1/apps/*",
    "POST /v1/appPriceSchedules",
    "POST /v2/appAvailabilities",
    "PATCH /v1/territoryAvailabilities/*",
];
/// Submitting for review. Opened by its own command only, and never together with the store.
pub(crate) const SUBMIT: &[&str] = &[
    "POST /v1/reviewSubmissions",
    "POST /v1/reviewSubmissionItems",
    "PATCH /v1/reviewSubmissionItems/*",
    "PATCH /v1/reviewSubmissions/*",
];
/// The one thing about an app itself that may be written.
const OF_AN_APP: &[&str] = &["contentRightsDeclaration"];

/// Lists of the whole account, which have to be narrowed to the app.
const WHOLE_ACCOUNT: &[&str] = &["/v1/builds"];
/// The same for everyone, so an id of these belongs to nobody.
const SHARED: &[&str] = &["appCategories", "territories"];

/// The ids that belong to the brief's app.
#[derive(Debug, Default)]
pub struct Bounds(HashSet<(String, String)>, &'static [&'static str]);

impl Bounds {
    /// Starts with the one app.
    pub fn new(app: &str) -> Bounds {
        Bounds(HashSet::from([("apps".to_owned(), app.to_owned())]), &[])
    }

    /// Lets one of the closed lists be written.
    pub(crate) fn open(&mut self, list: &'static [&'static str]) {
        self.1 = list;
    }

    /// Refuses a request that isn't ours to make.
    pub fn check(&self, method: &str, path: &str, body: &Value) -> Result<(), Trouble> {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let parts: Vec<&str> = path.split('/').collect();
        let line = format!("{method} {path}");
        if !ALLOWED.iter().chain(self.1).any(|a| fits(a, &line)) {
            return Err(Trouble::OutOfBounds(line));
        }
        // "/v1/<type>/<id>/…"
        if let [_, _, kind, id, ..] = parts[..] {
            self.know(kind, id)?;
        }
        if path == "/v1/apps" && !query.contains("filter[bundleId]=") {
            return Err(Trouble::OutOfBounds("a list of all the account's apps".to_owned()));
        }
        if WHOLE_ACCOUNT.contains(&path) {
            let app = query.split('&').find_map(|q| q.strip_prefix("filter[app]=")).unwrap_or("");
            self.know("apps", app)?;
        }
        let data = &body["data"];
        let names = data["attributes"].as_object().into_iter().flat_map(|a| a.keys());
        if data["type"] == "apps" && names.into_iter().any(|n| !OF_AN_APP.contains(&n.as_str())) {
            return Err(Trouble::OutOfBounds(format!("{line}, with something else about the app")));
        }
        // Not to take one back or something out of one, for example.
        let only = match parts[..] {
            [_, _, "reviewSubmissions", _] => json!({ "submitted": true }),
            [_, _, "reviewSubmissionItems", _] => json!({ "resolved": true }),
            _ => Value::Null,
        };
        if method != "GET"
            && !only.is_null()
            && *body != json!({ "data": { "type": parts[2], "id": parts[3], "attributes": only } })
        {
            return Err(Trouble::OutOfBounds(format!("{line}, for something else than submitting")));
        }
        if let Some(id) = data["id"].as_str() {
            // What is changed is what the address says.
            if parts.get(3) != Some(&id) || data["type"].as_str() != parts.get(2).copied() {
                return Err(Trouble::OutOfBounds(format!("{line}, with another id inside")));
            }
        }
        let related = data["relationships"].as_object().into_iter().flat_map(|r| r.values());
        // No target takes a link away.
        // What is made along with it has a name of our own, and points on to things that have to be known.
        let with = body["included"].as_array().into_iter().flatten();
        let ours: HashSet<&str> =
            with.clone().filter_map(|w| w["id"].as_str()).filter(|i| i.starts_with("${")).collect();
        let inner = with.filter_map(|w| w["relationships"].as_object()).flat_map(|r| r.values());
        for target in related
            .chain(inner)
            .map(|r| &r["data"])
            .filter(|d| !d.is_null())
            .chain([data].into_iter().filter(|d| d.is_array()))
        {
            for one in target.as_array().unwrap_or(&vec![target.clone()]) {
                let (kind, id) = (one["type"].as_str().unwrap_or(""), one["id"].as_str().unwrap_or(""));
                if !ours.contains(id) {
                    self.know(kind, id)?;
                }
            }
        }
        Ok(())
    }

    fn know(&self, kind: &str, id: &str) -> Result<(), Trouble> {
        if SHARED.contains(&kind) || self.0.contains(&(kind.to_owned(), id.to_owned())) {
            return Ok(());
        }
        Err(Trouble::OutOfBounds(format!("{kind} \"{id}\" wasn't read under the app the brief names")))
    }

    /// Learns the ids in an answer to a request that passed `check`. Never another app.
    pub fn learn(&mut self, answer: &Value) {
        for list in [&answer["data"], &answer["included"]] {
            for one in list.as_array().unwrap_or(&vec![list.clone()]) {
                if let (Some(kind), Some(id)) = (one["type"].as_str(), one["id"].as_str())
                    && kind != "apps"
                {
                    self.0.insert((kind.to_owned(), id.to_owned()));
                }
            }
        }
    }
}

fn fits(allowed: &str, line: &str) -> bool {
    let (mut a, mut b) = (allowed.split('/'), line.split('/'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some("*"), Some(id)) if !id.is_empty() => {}
            (Some(x), Some(y)) if x == y => {}
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no(bounds: &Bounds, method: &str, path: &str, body: &Value) {
        assert!(matches!(bounds.check(method, path, body), Err(Trouble::OutOfBounds(_))), "{method} {path}");
    }

    #[test]
    fn only_what_was_read_under_the_app() {
        let mut ours = Bounds::new("1");
        let none = Value::Null;
        ours.check("GET", "/v1/apps/1/appStoreVersions?limit=200", &none).unwrap();
        no(&ours, "GET", "/v1/apps/2/appStoreVersions", &none);
        no(&ours, "PATCH", "/v1/appStoreVersions/v", &none);
        ours.learn(
            &json!({ "data": [{ "type": "appStoreVersions", "id": "v" }, { "type": "apps", "id": "2" }] }),
        );
        let change = |id: &str| json!({ "data": { "type": "appStoreVersions", "id": id } });
        ours.check("PATCH", "/v1/appStoreVersions/v", &change("v")).unwrap();
        no(&ours, "PATCH", "/v1/appStoreVersions/v", &change("w"));
        no(&ours, "GET", "/v1/apps/2/appStoreVersions", &none);
    }

    #[test]
    fn everything_a_request_points_to_is_checked() {
        let ours = Bounds::new("1");
        let version = |app: &str| {
            json!({ "data": { "type": "appStoreVersions",
                "relationships": { "app": { "data": { "type": "apps", "id": app } } } } })
        };
        ours.check("POST", "/v1/appStoreVersions", &version("1")).unwrap();
        no(&ours, "POST", "/v1/appStoreVersions", &version("2"));
        let mut with_group = Bounds::new("1");
        with_group.learn(&json!({ "data": { "type": "betaGroups", "id": "g" } }));
        let builds = json!({ "data": [{ "type": "builds", "id": "b" }] });
        no(&with_group, "POST", "/v1/betaGroups/g/relationships/builds", &builds);
    }

    #[test]
    fn the_store_opens_for_content_rights_and_nothing_else_of_an_app() {
        let mut ours = Bounds::new("1");
        let change =
            |name: &str| json!({ "data": { "type": "apps", "id": "1", "attributes": { name: "x" } } });
        no(&ours, "PATCH", "/v1/apps/1", &change("contentRightsDeclaration"));
        ours.open(STORE);
        ours.check("PATCH", "/v1/apps/1", &change("contentRightsDeclaration")).unwrap();
        no(&ours, "PATCH", "/v1/apps/1", &change("bundleId"));
        no(&ours, "PATCH", "/v1/apps/2", &change("contentRightsDeclaration"));
        let price = |point: &str| {
            json!({ "data": { "type": "appPriceSchedules", "relationships": {
                    "manualPrices": { "data": [{ "type": "appPrices", "id": "${p}" }] } } },
                "included": [{ "type": "appPrices", "id": "${p}", "relationships": {
                    "appPricePoint": { "data": { "type": "appPricePoints", "id": point } } } }] })
        };
        no(&ours, "POST", "/v1/appPriceSchedules", &price("another app's"));
        ours.learn(&json!({ "data": [{ "type": "appPricePoints", "id": "p" }] }));
        ours.check("POST", "/v1/appPriceSchedules", &price("p")).unwrap();
    }

    #[test]
    fn submitting_opens_for_submitting_only() {
        let mut ours = Bounds::new("1");
        ours.learn(&json!({ "data": { "type": "reviewSubmissions", "id": "r" } }));
        let said =
            |about: Value| json!({ "data": { "type": "reviewSubmissions", "id": "r", "attributes": about } });
        let submit = said(json!({ "submitted": true }));
        no(&ours, "PATCH", "/v1/reviewSubmissions/r", &submit);
        ours.open(SUBMIT);
        ours.check("PATCH", "/v1/reviewSubmissions/r", &submit).unwrap();
        for other in
            [json!({ "canceled": true }), json!({ "submitted": true, "canceled": true }), Value::Null]
        {
            no(&ours, "PATCH", "/v1/reviewSubmissions/r", &said(other));
        }
        ours.learn(&json!({ "data": { "type": "reviewSubmissionItems", "id": "i" } }));
        let said = |about: Value| json!({ "data": { "type": "reviewSubmissionItems", "id": "i", "attributes": about } });
        ours.check("PATCH", "/v1/reviewSubmissionItems/i", &said(json!({ "resolved": true }))).unwrap();
        for other in [json!({ "removed": true }), json!({ "resolved": true, "removed": true }), Value::Null] {
            no(&ours, "PATCH", "/v1/reviewSubmissionItems/i", &said(other));
        }
        for sly in [
            json!({ "data": { "attributes": { "removed": true } } }),
            json!({ "data": { "type": "reviewSubmissionItems", "id": "i", "attributes": { "resolved": true },
                "relationships": {} } }),
        ] {
            no(&ours, "PATCH", "/v1/reviewSubmissionItems/i", &sly);
        }
        let content = json!({ "data": { "type": "apps", "id": "1", "attributes": { "contentRightsDeclaration": "x" } } });
        no(&ours, "PATCH", "/v1/apps/1", &content);
        let item = json!({ "data": { "type": "reviewSubmissionItems", "relationships": {
            "appStoreVersion": { "data": { "type": "appStoreVersions", "id": "another app's" } } } } });
        no(&ours, "POST", "/v1/reviewSubmissionItems", &item);
    }

    #[test]
    fn nothing_that_isnt_on_the_list() {
        let mut ours = Bounds::new("1");
        ours.learn(&json!({ "data": { "type": "reviewSubmissions", "id": "r" } }));
        let none = Value::Null;
        for (method, path) in [
            ("POST", "/v1/reviewSubmissions"),
            ("PATCH", "/v1/reviewSubmissions/r"),
            ("DELETE", "/v1/apps/1"),
            ("PATCH", "/v1/apps/1"),
            ("POST", "/v1/appPriceSchedules"),
            ("POST", "/v2/appAvailabilities"),
            ("GET", "/v1/apps/1/appStoreVersions/../../2"),
            ("GET", "/v1/users"),
            ("GET", "/v1/apps"),
            ("GET", "/v1/builds"),
            ("GET", "/v1/builds?filter[app]=2"),
            ("GET", "/v1/builds?filter[version]=1"),
        ] {
            no(&ours, method, path, &none);
        }
        ours.check("GET", "/v1/builds?filter[version]=1&filter[app]=1", &none).unwrap();
    }
}
