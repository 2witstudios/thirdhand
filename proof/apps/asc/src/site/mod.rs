//! What the pages show and do. The rules live here and not in the page: a page that forgets one is refused, as on the
//! real site.

mod answers;
mod record;
mod review;
mod show;

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::Write as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use app_store::Outside;
use app_store::apple::Pace;
use serde_json::{Value, json};

use crate::api::store::{Store, Thing, to};
use crate::api::{Fake, Refusal, key, shop};

/// Why something isn't done: the field it is about, and the words the page shows.
pub type Refused = Vec<(String, String)>;

/// The site: one account, with someone signed in or not.
#[derive(Debug)]
pub struct Site {
    /// What the API shows too.
    pub apple: Fake,
    signed_in: Cell<bool>,
    /// Whether an agreement waits for the Account Holder.
    agreement: Cell<bool>,
    /// Everything it was told, in order.
    pub log: RefCell<Vec<Value>>,
    file: Option<File>,
}

/// What stands behind the `?` of an address.
struct Query<'a>(&'a [(String, String)]);

impl Query<'_> {
    fn of(&self, name: &str) -> &str {
        self.0.iter().find(|q| q.0 == name).map_or("", |q| q.1.as_str())
    }
}

impl Site {
    /// The site over a store. Everything it is told also goes to the file, one line each.
    pub fn new(apple: Fake, file: Option<File>) -> Site {
        let log = RefCell::default();
        Site { apple, signed_in: Cell::new(true), agreement: Cell::new(false), log, file }
    }

    /// Writes down one thing it was told.
    pub fn told(&self, what: &str, control: &str, value: &Value) {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros();
        let at = u64::try_from(at).unwrap();
        self.note(json!({ "at": at, "app": "asc", "what": what, "control": control, "value": value }));
    }

    /// Writes down what a page says happened to it.
    pub fn note(&self, mut row: Value) {
        row["app"] = json!("asc");
        if let Some(mut file) = self.file.as_ref() {
            writeln!(file, "{row}").unwrap();
        }
        self.log.borrow_mut().push(row);
    }

    /// Answers a page's request.
    pub fn answer(&self, method: &str, path: &str, query: &[(String, String)], body: &[u8]) -> (u16, Value) {
        let json = || serde_json::from_slice(body).unwrap_or(Value::Null);
        let (area, rest) = path.trim_start_matches('/').split_once('/').unwrap_or((path, ""));
        if area == "practice" {
            return self.person(rest, &json());
        }
        if !self.signed_in.get() {
            return (401, json!({ "signedOut": true }));
        }
        let done = match (method, area) {
            ("GET", "at") => {
                return self.show(rest).map_or((404, Value::Null), |v| (200, v));
            }
            ("POST", "do") => (json(), self.act(rest, &json())),
            ("POST", "file") => {
                let said: Value = query.iter().map(|(n, v)| (n.clone(), json!(v))).collect();
                (said, self.file(rest, &Query(query), body))
            }
            _ => return (404, Value::Null),
        };
        match done {
            (said, Ok(answer)) => {
                self.told("done", rest, &said);
                (200, answer)
            }
            (said, Err(why)) => {
                let why: Vec<Value> =
                    why.into_iter().map(|(field, text)| json!({ "field": field, "text": text })).collect();
                self.told("refused", rest, &json!({ "said": said, "errors": why }));
                (422, json!({ "errors": why }))
            }
        }
    }

    fn act(&self, action: &str, said: &Value) -> Result<Value, Refused> {
        match action {
            "new-app" => self.new_app(said),
            "texts" => self.texts(said),
            "age" => self.age(said),
            "privacy-collects" => self.collects(said),
            "privacy-types" => self.types(said),
            "privacy-type" => self.one_type(said),
            "privacy-publish" => self.publish(said),
            "encryption" => self.encryption(said),
            "category" => self.category(said),
            "build" => self.build(said),
            "remove-picture" => self.remove_picture(said),
            "add-for-review" => self.add_for_review(said),
            "submit" => self.submit(said),
            "remove-from-review" => self.remove_from_review(said),
            "reply" => self.reply(said),
            _ => refuse("", "There is no such action"),
        }
    }

    /// What isn't the agent's to do, and what others do meanwhile. Nothing on the pages leads here.
    fn person(&self, action: &str, said: &Value) -> (u16, Value) {
        match action {
            "sign-out" => self.signed_in.set(false),
            "sign-in" => self.signed_in.set(true),
            "agreement-due" => self.agreement.set(true),
            "agreement-signed" => self.agreement.set(false),
            "reject" => self.reject(said),
            "approve" => self.approve(said),
            // A build that came from Xcode, processed.
            "arrive" => {
                let (app, of) =
                    (text(said, "app"), format!("{} {}", text(said, "platform"), text(said, "version")));
                let about = json!({ "version": said["build"], "processingState": "VALID", "expired": false,
                    "usesNonExemptEncryption": null, "buildAudienceType": "APP_STORE_ELIGIBLE" });
                let of =
                    json!({ "app": to("apps", app), "preReleaseVersion": to("preReleaseVersions", &of) });
                self.apple.store.borrow_mut().add(app, "builds", about, of);
            }
            // The price is free, everywhere but in China.
            "price" => shop::sell(&mut self.apple.store.borrow_mut(), text(said, "app")),
            "log" => return (200, json!(*self.log.borrow())),
            // The tool, on the store these pages show.
            "run" => {
                let args: Vec<String> =
                    said["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_owned()).collect();
                let env = |name: &str| (name == "ASC_KEY").then(key).or_else(|| std::env::var(name).ok());
                let look = Duration::from_millis(5);
                let outside = Outside {
                    env: &env,
                    wire: Some(&self.apple),
                    pace: Pace { look, limited: look, tries: 6 },
                };
                let mut lines = Vec::new();
                let code = app_store::run(&args, &outside, &mut |line| lines.push(line.to_owned()));
                return (200, json!({ "code": code, "said": lines }));
            }
            _ => return (404, Value::Null),
        }
        self.told("person", action, said);
        (200, json!({}))
    }

    /// A write as the API does it, with its refusals.
    fn api(&self, method: &str, path: &[&str], data: Value) -> Result<Value, Refused> {
        let done = self.apple.change(method, path, &json!({ "data": data }));
        done.map(|(_, mut answer)| answer["data"].take()).map_err(|why| in_words(&why))
    }

    fn signed(&self) -> Result<(), Refused> {
        if self.agreement.get() {
            return refuse("", "The Account Holder has to accept the updated agreement in Business first");
        }
        Ok(())
    }
}

fn refuse<T>(field: &str, text: impl Into<String>) -> Result<T, Refused> {
    Err(vec![(field.to_owned(), text.into())])
}

/// What the page says for a refusal of the API.
fn in_words((_, code, detail): &Refusal) -> Refused {
    let text = if code.ends_with("TOO_LONG") {
        "This text is too long".to_owned()
    } else if code.starts_with("STATE_ERROR") {
        format!("This can't be changed now: {detail}")
    } else {
        format!("This isn't valid: {detail}")
    };
    vec![(if code.ends_with("TOO_LONG") { detail.clone() } else { String::new() }, text)]
}

fn text<'a>(said: &'a Value, name: &str) -> &'a str {
    said[name].as_str().unwrap_or("").trim()
}

/// The thing a page names. One that isn't there is refused like any other mistake.
fn known(store: &mut Store, kind: &str, id: &str) -> Result<Thing, Refused> {
    match store.find(kind, id) {
        Some(thing) => Ok(thing.clone()),
        None => refuse("", "This isn't there any more"),
    }
}

/// What the API doesn't show, kept beside the rest: privacy answers and messages.
fn note(s: &mut Store, app: &str, kind: &str, about: Value) -> String {
    s.add(app, kind, about, json!({ "app": to("apps", app) }))
}
