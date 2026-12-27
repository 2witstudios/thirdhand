//! What the tool may touch at all, whatever a command asks for.

use app_store::bounds::Bounds;
use app_store::trouble::Trouble;
use serde_json::{Value, json};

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
