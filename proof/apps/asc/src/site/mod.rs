//! What the pages show and do. The rules live here and not in the page: a page that forgets one is refused, as on the
//! real site.

mod account;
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
use app_store::programs::Programs;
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
    /// Who was let into the account from its pages.
    people: RefCell<Vec<Value>>,
    /// What whoever is signed in may do.
    role: Cell<Role>,
    /// Everything it was told, in order.
    pub log: RefCell<Vec<Value>>,
    file: Option<File>,
    /// What it is called in the log.
    name: String,
}

/// The roles that differ on these pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// The Account Holder and Admins: everything.
    Admin,
    /// All but what is said to Apple for the whole account or as a trader, and who has access.
    AppManager,
    /// Only looks at these pages.
    Developer,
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
        Site {
            apple,
            signed_in: Cell::new(true),
            agreement: Cell::new(false),
            people: RefCell::default(),
            role: Cell::new(Role::Admin),
            log,
            file,
            name: "asc".to_owned(),
        }
    }

    /// The same under another name in the log.
    #[must_use]
    pub fn named(self, name: &str) -> Site {
        Site { name: name.to_owned(), ..self }
    }

    /// Writes down one thing it was told.
    pub fn told(&self, what: &str, control: &str, value: &Value, by: &str) {
        self.note(json!({ "at": micros(), "what": what, "control": control, "value": value, "by": by }));
    }

    /// Writes down what a page says happened to it, and when that came here: a page has a clock of its own.
    pub fn note(&self, mut row: Value) {
        row["app"] = json!(self.name);
        row["came"] = json!(micros());
        if let Some(mut file) = self.file.as_ref() {
            writeln!(file, "{row}").unwrap();
        }
        self.log.borrow_mut().push(row);
    }

    /// Answers a page's request. Everything but a look is written down, with what came of it.
    pub fn answer(&self, method: &str, path: &str, query: &[(String, String)], body: &[u8]) -> (u16, Value) {
        let (area, rest) = path.trim_start_matches('/').split_once('/').unwrap_or((path, ""));
        let said: Value = if area == "file" {
            query.iter().map(|(n, v)| (n.clone(), json!(v))).collect()
        } else {
            serde_json::from_slice(body).unwrap_or(Value::Null)
        };
        if (method, area) == ("GET", "at") {
            return if self.signed_in.get() {
                self.show(rest).map_or((404, Value::Null), |v| (200, v))
            } else {
                (401, json!({ "signedOut": true }))
            };
        }
        if (method, path) == ("GET", "/practice/log") {
            return (200, json!(*self.log.borrow()));
        }
        // The use of a control that caused it, as the page says.
        let query_by = Query(query);
        let by = query_by.of("by");
        let (status, done) = match (method, area) {
            ("POST", "practice") => (422, self.person(rest, &said)),
            ("POST", "do" | "file") if !self.signed_in.get() => (401, refuse("", "Your session has ended")),
            ("POST", "do" | "file") if !self.may(rest) => {
                (403, refuse("", "Your role doesn’t allow this. Ask the Account Holder or an Admin"))
            }
            ("POST", "do") => (422, self.act(rest, &said)),
            ("POST", "file") => (422, self.file(rest, &Query(query), body)),
            _ => (404, refuse("", format!("There is no {method} {path}"))),
        };
        match done {
            Ok(answer) => {
                self.told(if area == "practice" { "person" } else { "done" }, rest, &said, by);
                (200, answer)
            }
            Err(why) => (status, self.refused(rest, &said, why, by)),
        }
    }

    /// Writes down a refusal, and says it as the pages expect it.
    pub fn refused(&self, action: &str, said: &Value, why: Refused, by: &str) -> Value {
        let why: Vec<Value> =
            why.into_iter().map(|(field, text)| json!({ "field": field, "text": text })).collect();
        self.told("refused", action, &json!({ "said": said, "errors": why }), by);
        json!({ "errors": why })
    }

    fn may(&self, action: &str) -> bool {
        match self.role.get() {
            Role::Admin => true,
            Role::AppManager => !["compliance", "agreement", "access"].contains(&action),
            Role::Developer => false,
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
            "edit-item" => self.edit_item(said),
            "remove-item" => self.remove_item(said),
            "submit" => self.submit(said),
            "remove-from-review" => self.remove_from_review(said),
            "reply" => self.reply(said),
            "reply-draft" => self.draft(said),
            "compliance" => self.compliance(said),
            "agreement" => self.accept(said),
            "access" => self.access(said),
            "release" => self.release(said),
            // The pages whose button says too little: only what they sent is kept, in the log.
            "go-on" | "visibility" | "at-once" => Ok(json!({})),
            _ => refuse("", "There is no such action"),
        }
    }

    /// What isn't the agent's to do, and what others do meanwhile. Nothing on the pages leads here.
    fn person(&self, action: &str, said: &Value) -> Result<Value, Refused> {
        match action {
            "sign-out" => self.signed_in.set(false),
            "sign-in" => self.signed_in.set(true),
            "agreement-due" => self.agreement.set(true),
            "agreement-signed" => self.agreement.set(false),
            "role" => self.role.set(match text(said, "role") {
                "admin" => Role::Admin,
                "app-manager" => Role::AppManager,
                "developer" => Role::Developer,
                _ => return refuse("role", "There is no such role"),
            }),
            "beside" => self.beside(said)?,
            "reject" => self.reject(said)?,
            "approve" => self.approve(said["waits"] == true)?,
            "document-accepted" => self.document_accepted(said)?,
            // A build that came from Xcode, processed.
            "arrive" => {
                let mut store = self.apple.store.borrow_mut();
                let app = known(&mut store, "apps", text(said, "app"))?.id;
                let of = format!("{} {}", text(said, "platform"), text(said, "version"));
                let about = json!({ "version": text(said, "build"), "processingState": "VALID", "expired": false,
                    "usesNonExemptEncryption": null, "buildAudienceType": "APP_STORE_ELIGIBLE" });
                let of =
                    json!({ "app": to("apps", &app), "preReleaseVersion": to("preReleaseVersions", &of) });
                store.add(&app, "builds", about, of);
            }
            // The price is free, everywhere but in China.
            "price" => {
                let mut store = self.apple.store.borrow_mut();
                let app = known(&mut store, "apps", text(said, "app"))?.id;
                if store.all("appPriceSchedules").any(|s| s.app == app) {
                    return refuse("", "This app has a price");
                }
                shop::sell(&mut store, &app);
            }
            "run" => return Ok(self.run(said)),
            _ => return refuse("", "There is no such action"),
        }
        Ok(json!({}))
    }

    /// Runs the tool on the account that these pages show.
    fn run(&self, said: &Value) -> Value {
        let args = said["args"].as_array().into_iter().flatten();
        let args: Vec<String> = args.map(|a| a.as_str().unwrap_or("").to_owned()).collect();
        let env = |name: &str| (name == "ASC_KEY").then(key).or_else(|| std::env::var(name).ok());
        let look = Duration::from_millis(5);
        let pace = Pace { look, limited: look, tries: 6 };
        let own = std::env::temp_dir().join(format!("asc-{}", std::process::id()));
        let outside = Outside {
            env: &env,
            wire: Some(&self.apple),
            pace,
            now: &app_store::moment::now,
            person: None,
            hidden: app_store::secrets::Secrets::default(),
            programs: Programs::only_from(own.clone()),
            keeps: Some(own.join("kept")),
            page: None,
        };
        let mut lines = Vec::new();
        let code = app_store::run(&args, &outside, &mut |line| lines.push(line.to_owned()));
        json!({ "code": code, "said": lines })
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

fn micros() -> u64 {
    u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()).unwrap()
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
