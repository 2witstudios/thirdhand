//! Holds every request and answer of the practice copy against Apple's own description of its API.
//!
//! Apple's file has no licence that lets us pass it on, so it isn't here. `APPLE_API_FILE=<openapi.oas.json>`
//! turns the check on; without it nothing is checked. `crates/app-store/apple-file.sh` fetches the file and runs the tests.

use std::sync::OnceLock;

use serde_json::{Value, json};

static FILE: OnceLock<Option<Value>> = OnceLock::new();

/// Apple's file, if it is at hand.
pub fn file() -> Option<&'static Value> {
    let read = || {
        let path = std::env::var("APPLE_API_FILE").ok()?;
        Some(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
    };
    FILE.get_or_init(read).as_ref()
}

/// Fails the test when a request or its answer isn't as Apple describes it. `invented` is the one field of an answer
/// that this test fills with what Apple's file doesn't know, on purpose.
pub fn check(
    method: &str,
    path: &str,
    body: &Value,
    status: u16,
    answer: &Value,
    invented: Option<&'static str>,
) {
    let Some(api) = file() else { return };
    // A server in trouble answers as it likes.
    if status >= 500 {
        return;
    }
    let mut found = compare(api, method, path, body, status, answer);
    if let Some(field) = invented {
        let end = format!(".{field}");
        found.retain(|f| !(f.starts_with("answered.") && f.split(": ").next().unwrap().ends_with(&end)));
    }
    assert!(found.is_empty(), "{method} {path} → {status}\n{}\n{body}\n{answer}", found.join("\n"));
}

fn compare(api: &Value, method: &str, path: &str, body: &Value, status: u16, answer: &Value) -> Vec<String> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let paths = api["paths"].as_object().unwrap();
    let same = |theirs: &str| {
        let (a, b): (Vec<_>, Vec<_>) = (theirs.split('/').collect(), path.split('/').collect());
        a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| x == y || x.starts_with('{'))
    };
    let Some(theirs) = paths.iter().find(|(p, _)| same(p)).map(|(_, v)| &v[method.to_lowercase()]) else {
        return vec!["Apple has no such address".to_owned()];
    };
    if theirs.is_null() {
        return vec!["Apple has no such method there".to_owned()];
    }
    let mut found = Vec::new();
    let known: Vec<&str> =
        theirs["parameters"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str()).collect();
    for name in query.split('&').filter_map(|q| q.split_once('=')).map(|q| q.0) {
        if name != "cursor" && !known.contains(&name) {
            found.push(format!("no such parameter: {name}"));
        }
    }
    for p in theirs["parameters"].as_array().into_iter().flatten() {
        let start = format!("{}=", p["name"].as_str().unwrap());
        let choices = p["schema"]["items"]["enum"].as_array().cloned().unwrap_or_default();
        let said = query.split('&').filter_map(|q| q.strip_prefix(&start)).flat_map(|v| v.split(','));
        for value in said.filter(|v| !choices.is_empty() && !choices.contains(&json!(v))) {
            found.push(format!("{start}{value} isn't a choice"));
        }
    }
    let wanted = &theirs["requestBody"]["content"]["application/json"]["schema"];
    match (wanted.is_null(), body.is_null()) {
        (true, true) => {}
        // A request that Apple would refuse has to be refused here as well.
        (false, false) => {
            let wrong = fits(api, wanted, body, "sent");
            if status < 300 {
                found.extend(wrong);
            }
        }
        _ => found.push("a body where there is none, or none where there is one".to_owned()),
    }
    let answers = &theirs["responses"][status.to_string()];
    if answers.is_null() {
        found.push(format!("Apple doesn't answer {status} here"));
    } else if let Some(schema) = answers["content"]["application/json"].get("schema") {
        // Some things have no body for "none", which Apple's file doesn't describe.
        if !(answer.get("data").is_some_and(Value::is_null)) {
            found.extend(fits(api, schema, answer, "answered"));
        }
    } else if !answer.is_null() {
        found.push("an answer where Apple has none".to_owned());
    }
    found
}

/// Where a value isn't as the schema says.
fn fits(api: &Value, schema: &Value, value: &Value, at: &str) -> Vec<String> {
    // It can stand beside a reference, too.
    let nullable = schema["nullable"] == true;
    let schema = resolve(api, schema);
    if let Some(choices) = schema["oneOf"].as_array() {
        let each: Vec<Vec<String>> = choices.iter().map(|c| fits(api, c, value, at)).collect();
        return each.into_iter().min_by_key(Vec::len).unwrap_or_default();
    }
    if value.is_null() {
        // Apple's own examples answer null for what its file calls a plain text.
        // And a link is taken away with null, which its file doesn't say; fastlane does it so.
        let unlinks = at.contains(".relationships.") && at.ends_with(".data");
        let fine = nullable || schema["nullable"] == true || at.starts_with("answered") || unlinks;
        return if fine { vec![] } else { vec![format!("{at}: null")] };
    }
    if let Some(choices) = schema["enum"].as_array() {
        return if choices.contains(value) { vec![] } else { vec![format!("{at}: {value} isn't a choice")] };
    }
    let mut found = Vec::new();
    match value {
        Value::Object(fields) => {
            let (known, needed) = properties(api, schema);
            for (name, inner) in fields {
                match known.iter().find(|(n, _)| n == name) {
                    Some((_, s)) => found.extend(fits(api, s, inner, &format!("{at}.{name}"))),
                    None => found.push(format!("{at}.{name}: Apple has no such field")),
                }
            }
            let missing = needed.iter().filter(|n| !fields.contains_key(**n));
            found.extend(missing.map(|n| format!("{at}.{n}: missing")));
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                found.extend(fits(api, &schema["items"], item, &format!("{at}[{i}]")));
            }
        }
        _ => {
            let kind = match value {
                Value::Bool(_) => "boolean",
                Value::Number(_) => "integer",
                _ => "string",
            };
            if schema["type"] != kind {
                found.push(format!("{at}: a {kind}, and Apple has {}", schema["type"]));
            }
        }
    }
    found
}

fn resolve<'a>(api: &'a Value, schema: &'a Value) -> &'a Value {
    let mut at = schema;
    while let Some(name) = at["$ref"].as_str() {
        at = &api["components"]["schemas"][name.rsplit('/').next().unwrap()];
    }
    at
}

/// The fields of an object, also when Apple puts them together from several, and which are needed.
fn properties<'a>(api: &'a Value, schema: &'a Value) -> (Vec<(&'a str, &'a Value)>, Vec<&'a str>) {
    let own = schema["properties"].as_object().into_iter().flatten().map(|(n, s)| (n.as_str(), s));
    let mut known: Vec<(&str, &Value)> = own.collect();
    let mut needed: Vec<&str> =
        schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    for part in schema["allOf"].as_array().into_iter().flatten() {
        let (k, n) = properties(api, resolve(api, part));
        known.extend(k);
        needed.extend(n);
    }
    (known, needed)
}

/// The check itself, on a small description made up here.
#[test]
fn the_check_notices() {
    let api = serde_json::json!({
        "components": { "schemas": { "Name": { "type": "string" } } },
        "paths": { "/v1/things/{id}": { "patch": {
            "parameters": [{ "name": "include" }],
            "requestBody": { "content": { "application/json": { "schema": {
                "type": "object", "required": ["name"],
                "properties": { "name": { "$ref": "#/components/schemas/Name" }, "size": { "enum": ["S", "L"] } }
            } } } },
            "responses": { "204": {} }
        } } }
    });
    let one = |method: &str, path: &str, body: Value, status: u16, answer: Value| {
        compare(&api, method, path, &body, status, &answer).join("; ")
    };
    let good = serde_json::json!({ "name": "a", "size": "S" });
    assert_eq!(one("PATCH", "/v1/things/1?include=x", good.clone(), 204, Value::Null), "");
    for (body, says) in [
        (serde_json::json!({}), "sent.name: missing"),
        (serde_json::json!({ "name": 1 }), "a integer"),
        (serde_json::json!({ "name": "a", "colour": "red" }), "no such field"),
        (serde_json::json!({ "name": "a", "size": "M" }), "isn't a choice"),
        (serde_json::json!({ "name": null }), "null"),
        (Value::Null, "a body where there is none"),
    ] {
        let found = one("PATCH", "/v1/things/1", body, 204, Value::Null);
        assert!(found.contains(says), "{says}: {found}");
    }
    assert!(
        one("PATCH", "/v1/things/1?sort=x", good.clone(), 204, Value::Null).contains("no such parameter")
    );
    assert!(one("PATCH", "/v1/things/1", good.clone(), 201, Value::Null).contains("doesn't answer 201"));
    assert!(one("PATCH", "/v1/things/1", good.clone(), 204, good.clone()).contains("an answer where"));
    assert!(one("POST", "/v1/things/1", good.clone(), 204, Value::Null).contains("no such method"));
    assert!(one("PATCH", "/v1/thing/1", good, 204, Value::Null).contains("no such address"));
}
