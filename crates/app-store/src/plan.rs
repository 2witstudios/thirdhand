//! What Apple has beside what the brief says, and the requests that would close the gap.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::check::Media;
use crate::moment::moment;

/// The comparison of a whole brief.
#[derive(Debug, Default)]
pub struct Plan {
    /// What already is as the brief says, for people to read.
    pub same: Vec<String>,
    /// What isn't, with what would change it.
    pub writes: Vec<Write>,
    /// What only the person can settle. Nothing is written while there is one.
    pub questions: Vec<String>,
    /// What Apple or another step has to do first.
    pub waiting: Vec<Waiting>,
    /// What will differ once the writes are done. It can't be written yet.
    pub later: Vec<Change>,
    /// What differs and only `app-store store` may write.
    pub store: Vec<Change>,
    /// Every place for pictures that isn't as the brief says: what is in it, and what will be.
    pub(crate) slots: Vec<Change>,
}

/// Something that isn't there yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// What.
    pub what: String,
    /// Whether it comes by itself, or needs another step.
    pub soon: bool,
}

/// One request, and what it changes.
#[derive(Clone, Debug)]
pub struct Write {
    /// The changes it makes.
    pub changes: Vec<Change>,
    /// How.
    pub act: Act,
}

/// How a change is made.
#[derive(Clone, Debug)]
pub enum Act {
    /// One request to the API.
    Send {
        /// POST, PATCH or DELETE.
        method: &'static str,
        /// Where.
        path: String,
        /// With what.
        body: Value,
    },
    /// Reserve a place in the asset library, if there isn't one, and send the file.
    Upload {
        /// The file.
        media: Media,
        /// The library's id.
        library: String,
        /// The place already reserved for it.
        reserved: Option<Value>,
    },
}

/// One value that isn't as the brief says.
#[derive(Clone, Debug)]
pub struct Change {
    /// Such as `en-US description`.
    pub what: String,
    /// What Apple has.
    pub have: Value,
    /// What the brief says.
    pub want: Value,
}

impl Act {
    /// One request to the API.
    pub fn send(method: &'static str, path: String, body: Value) -> Act {
        Act::Send { method, path, body }
    }
}

impl Change {
    /// Whether something is there that would be gone. "NONE" and "no" are answers too: nothing shows who gave them.
    pub(crate) fn replaces(&self) -> bool {
        !self.have.is_null() && self.have != ""
    }

    /// Whether it is part of the demo account. That goes to App Review and is shown to nobody, the old one included.
    pub(crate) fn is_secret(&self) -> bool {
        ["review demo name", "review demo password"].contains(&self.what.as_str())
    }

    /// All of it, word for word. What is shown can be cut short.
    pub(crate) fn exact(&self) -> String {
        json!([self.what, self.have, self.want]).to_string()
    }
}

impl Write {
    /// One request that makes one change.
    pub fn one(what: String, have: Value, want: Value, act: Act) -> Write {
        Write { changes: vec![Change { what, have, want }], act }
    }

    /// What it changes, to tell whether a write that Apple accepted had to be planned again.
    pub fn name(&self) -> String {
        self.changes.iter().map(|c| c.what.as_str()).collect::<Vec<_>>().join(", ")
    }
}

/// One value to compare: its name for people, its name at Apple, and what it should be.
#[derive(Debug)]
pub struct Want<'a>(pub String, pub &'a str, pub Value);

impl Plan {
    /// Compares the attributes of one thing. Returns those that differ, for a request to set.
    pub fn compare(&mut self, have: &Value, wants: Vec<Want<'_>>) -> (Vec<Change>, Map<String, Value>) {
        let (mut changes, mut attributes) = (Vec::new(), Map::new());
        for Want(what, name, want) in wants {
            let now = &have["attributes"][name];
            if alike(name, now, &want) {
                self.same.push(what);
            } else {
                changes.push(Change { what, have: now.clone(), want: want.clone() });
                // An empty text in the brief means that there is none.
                attributes.insert(name.to_owned(), if want == "" { Value::Null } else { want });
            }
        }
        (changes, attributes)
    }

    /// Compares a thing that exists, and plans one request for all that differs.
    pub fn patch(&mut self, have: &Value, wants: Vec<Want<'_>>) {
        let (changes, attributes) = self.compare(have, wants);
        if !changes.is_empty() {
            let (kind, id) = (&have["type"], &have["id"]);
            let path = format!("/v1/{}/{}", kind.as_str().unwrap_or(""), id.as_str().unwrap_or(""));
            let body = json!({ "data": { "type": kind, "id": id, "attributes": attributes } });
            self.writes.push(Write { changes, act: Act::Send { method: "PATCH", path, body } });
        }
    }

    /// Plans a thing that doesn't exist yet, under its parent. `also` is what it needs besides the values.
    pub fn create(&mut self, kind: &str, also: Value, parent: (&str, &Value), wants: Vec<Want<'_>>) {
        let (mut changes, mut attributes) = self.compare(&Value::Null, wants);
        if changes.is_empty() {
            let what = format!("{} {kind}", also["locale"].as_str().unwrap_or("the")).trim().to_owned();
            changes.push(Change { what, have: Value::Null, want: json!("one") });
        }
        attributes.retain(|_, v| !v.is_null());
        attributes.extend(also.as_object().cloned().unwrap_or_default());
        let mut data = json!({ "type": kind, "relationships": { parent.0: { "data": link(parent.1) } } });
        if !attributes.is_empty() {
            data["attributes"] = Value::Object(attributes);
        }
        let act = Act::Send { method: "POST", path: format!("/v1/{kind}"), body: json!({ "data": data }) };
        self.writes.push(Write { changes, act });
    }

    /// Takes in the comparison of price, countries and content rights, which only `store` may write.
    pub(crate) fn take_store(&mut self, shop: Plan) {
        self.questions.extend(shop.questions);
        self.waiting.extend(shop.waiting);
        self.same.extend(shop.same);
        self.store = shop.writes.into_iter().flat_map(|w| w.changes).collect();
    }

    /// Nothing left to write, to ask or to wait for.
    pub fn done(&self) -> bool {
        self.writes.is_empty()
            && self.questions.is_empty()
            && self.waiting.is_empty()
            && self.later.is_empty()
            && self.store.is_empty()
    }
}

/// Only the type and id of a thing.
pub fn link(thing: &Value) -> Value {
    json!({ "type": thing["type"], "id": thing["id"] })
}

/// Word for word, except that no text and an empty text are the same, as are two ways to write one moment.
fn alike(name: &str, have: &Value, want: &Value) -> bool {
    match (have, want) {
        (Value::Null, Value::String(s)) | (Value::String(s), Value::Null) => s.is_empty(),
        (Value::String(a), Value::String(b)) if name.ends_with("Date") => moment(a) == moment(b),
        (Value::String(a), Value::String(b)) => a.replace("\r\n", "\n") == *b,
        _ => have == want,
    }
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_secret() {
            return write!(f, "{}: Apple has another one, or none", self.what);
        }
        if let (Value::String(a), Value::String(b)) = (&self.have, &self.want)
            && a.len().max(b.len()) > 80
        {
            let at = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
            let from = |s: &str| short(&s.chars().skip(at.saturating_sub(10)).collect::<String>());
            return write!(
                f,
                "{}: from character {}, Apple has {} and the brief says {}",
                self.what,
                at + 1,
                from(a),
                from(b)
            );
        }
        write!(f, "{}: Apple has {}, the brief says {}", self.what, say(&self.have), say(&self.want))
    }
}

fn say(value: &Value) -> String {
    match value {
        Value::Null => "nothing".to_owned(),
        Value::String(s) if s.is_empty() => "nothing".to_owned(),
        Value::String(s) => short(s),
        Value::Array(list) => list.iter().map(say).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

/// The beginning of a text, in quotes, on one line.
fn short(text: &str) -> String {
    let line = text.replace('\n', "\\n");
    let cut: String = line.chars().take(60).collect();
    if cut.len() < line.len() { format!("\"{cut}…\"") } else { format!("\"{cut}\"") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alike_means_word_for_word() {
        assert!(alike("description", &json!("a\r\nb"), &json!("a\nb")));
        assert!(alike("subtitle", &Value::Null, &json!("")));
        assert!(alike(
            "earliestReleaseDate",
            &json!("2027-01-10T01:00:00-08:00"),
            &json!("2027-01-10T09:00:00Z")
        ));
        for (a, b) in [("Fast.", "fast."), ("a b", "a  b"), ("caf\u{e9}", "cafe\u{301}"), ("x", "")] {
            assert!(!alike("description", &json!(a), &json!(b)), "{a} {b}");
        }
        assert!(!alike("gambling", &Value::Null, &json!(false)));
    }

    #[test]
    fn a_new_thing_without_values_still_says_what_it_is() {
        let mut plan = Plan::default();
        let parent = json!({ "type": "appStoreVersions", "id": "v" });
        plan.create("texts", json!({ "locale": "fr-FR" }), ("version", &parent), vec![]);
        assert_eq!(plan.writes[0].name(), "fr-FR texts");
    }

    #[test]
    fn a_long_difference_is_shown_where_it_begins() {
        let text = "x".repeat(100);
        let change = Change {
            what: "en-US description".to_owned(),
            have: json!(format!("{text}old")),
            want: json!(format!("{text}new")),
        };
        let says = change.to_string();
        assert!(says.contains("from character 101"), "{says}");
        assert!(says.contains("old") && says.contains("new"), "{says}");
    }
}
