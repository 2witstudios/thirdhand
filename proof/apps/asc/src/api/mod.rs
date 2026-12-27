//! A practice copy of App Store Connect's API. It keeps what it is told, refuses what Apple refuses, takes time,
//! and loses connections when a test asks for it. It is ours, written from Apple's documentation, and checked
//! against Apple's own file by `apple_file` when that is at hand.

pub mod apple_file;
mod late;
pub(crate) mod review;
pub(crate) mod rules;
pub mod shop;
mod signed;
pub mod store;
mod uploads;

use std::cell::RefCell;

use app_store::wire::{Answer, Body, Request, Sent, Wire};
use serde_json::{Value, json};

pub use signed::key;
use store::{NEIGHBOUR, Store, Thing, account};

/// What goes wrong with a request.
#[derive(Clone, Copy, Debug)]
pub enum Fault {
    /// It arrives and is done, and the answer is lost.
    LostAfter,
    /// It is lost on its way.
    LostBefore,
    /// There is no connection.
    NotSent,
    /// Apple answers this status instead of doing it.
    Status(u16),
    /// Apple does it and still answers 500.
    DoneBut500,
    /// An agreement is missing.
    Agreement,
    /// The answer is lost, and it is done only when this many other requests have come.
    Late(u32),
    /// Done, and right after it someone else takes our app out of France.
    Meanwhile,
}

/// When something goes wrong: at the requests this matches, after letting some pass, for some times.
#[derive(Debug)]
struct Planned {
    matches: String,
    pass: u32,
    times: u32,
    fault: Fault,
}

/// The practice copy.
#[derive(Debug)]
pub struct Fake {
    /// All it knows, which the pages show too.
    pub store: RefCell<Store>,
    faults: RefCell<Vec<Planned>>,
    /// Every request that arrived, as `METHOD /path?query`.
    pub log: RefCell<Vec<String>>,
    /// Requests that reached into the neighbour's app.
    pub trespasses: RefCell<Vec<String>>,
    /// Bytes put for each asset, by offset.
    parts: RefCell<Vec<(String, u64, u64)>>,
    /// How many looks Apple needs to finish a picture.
    pub slow: u32,
    /// How many times a new thing is missing from lists.
    pub lag: u32,
    /// Why Apple refuses the builds it gets.
    pub refuses: Option<&'static str>,
    /// What Apple changes in a text it accepts.
    pub mangle: Option<(&'static str, &'static str)>,
    /// Takes a second draft, and a version that is in one already. Nobody knows how strict Apple is.
    pub lenient: bool,
    /// Whether a submission that is sent again gets a new time. Nobody knows.
    pub renews: bool,
    /// Whether Apple shows that something rejected was marked as mended. Nobody knows.
    pub shows_mended: bool,
    /// The field that a test fills with something Apple's file doesn't know.
    pub invented: Option<&'static str>,
    /// How many reads after a write still see everything as it was before.
    pub stale: u32,
    before: RefCell<Option<(u32, Store)>>,
    /// Each time something was sent to App Review: the version and its build.
    pub submitted: RefCell<Vec<String>>,
    /// Requests that are still on their way, with how many others come before each.
    late: RefCell<Vec<(u32, String, String, Value)>>,
}

/// A refusal in Apple's words.
pub type Refusal = (u16, &'static str, String);

impl Default for Fake {
    fn default() -> Fake {
        Fake::new()
    }
}

impl Fake {
    /// Two apps, each with a released version.
    pub fn new() -> Fake {
        Fake::with(account())
    }

    /// What an account already holds.
    pub fn with(store: Store) -> Fake {
        Fake {
            store: RefCell::new(store),
            faults: RefCell::default(),
            log: RefCell::default(),
            trespasses: RefCell::default(),
            parts: RefCell::default(),
            slow: 1,
            lag: 0,
            refuses: None,
            mangle: None,
            lenient: false,
            renews: true,
            shows_mended: true,
            invented: None,
            stale: 0,
            before: RefCell::default(),
            submitted: RefCell::default(),
            late: RefCell::default(),
        }
    }

    /// Plans something to go wrong at requests that hold this text, after `pass` of them, `times` times.
    pub fn fault(&self, matches: &str, pass: u32, times: u32, fault: Fault) {
        self.faults.borrow_mut().push(Planned { matches: matches.to_owned(), pass, times, fault });
    }

    /// The requests that weren't reading, without uploads.
    pub fn writes(&self) -> Vec<String> {
        let log = self.log.borrow();
        log.iter().filter(|l| !l.starts_with("GET ") && !l.starts_with("PUT ")).cloned().collect()
    }

    fn planned(&self, line: &str) -> Option<Fault> {
        let mut faults = self.faults.borrow_mut();
        for f in faults.iter_mut().filter(|f| f.times > 0 && line.contains(&f.matches)) {
            if f.pass > 0 {
                f.pass -= 1;
            } else {
                f.times -= 1;
                return Some(f.fault);
            }
        }
        None
    }

    fn put(&self, request: &Request) -> (u16, Value) {
        assert!(
            !request.headers.iter().any(|(n, _)| n == "Authorization"),
            "the token went to the file store"
        );
        let Body::Part { file, offset, length } = &request.body else { return (400, Value::Null) };
        assert!(file.metadata().unwrap().len() >= offset + length);
        let id = request.url.rsplit('/').next().unwrap().to_owned();
        self.parts.borrow_mut().push((id, *offset, *length));
        (200, Value::Null)
    }

    fn handle(&self, method: &str, path: &str, body: &Value) -> Result<(u16, Value), Refusal> {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let ask =
            |name: &str| query.split('&').find_map(|q| q.strip_prefix(&format!("{name}="))).unwrap_or("");
        let parts: Vec<&str> = path.split('/').skip(2).collect();
        self.trespass(&parts, body, &format!("{method} {path}"));
        match (method, parts.as_slice()) {
            ("GET", ["appAssetLibraryRefData"]) => Ok((200, rules::reference())),
            ("GET", ["apps"]) => {
                let store = self.store.borrow();
                let like = |t: &&Thing| t.text("bundleId").starts_with(ask("filter[bundleId]"));
                Ok(page(&store.all("apps").filter(like).collect::<Vec<_>>(), |t| t.show(""), query))
            }
            ("GET", ["builds"]) => {
                self.process();
                let store = self.store.borrow();
                let asked = store.all("builds").filter(|b| {
                    b.app == ask("filter[app]")
                        && b.text("version") == ask("filter[version]")
                        && b.linked("preReleaseVersion")
                            == format!("{} {}", ask("filter[preReleaseVersion.platform]"), {
                                ask("filter[preReleaseVersion.version]")
                            })
                });
                Ok(page(&asked.collect::<Vec<_>>(), |t| t.show(""), query))
            }
            ("GET", ["appStoreVersions", id, "build"]) => {
                let mut store = self.store.borrow_mut();
                let build = store.find("appStoreVersions", id).unwrap().linked("build").to_owned();
                Ok((200, json!({ "data": store.find("builds", &build).map(|b| b.show("")) })))
            }
            ("GET", ["betaGroups", id, "relationships", "builds"]) => {
                let mut store = self.store.borrow_mut();
                let builds = store.find("betaGroups", id).unwrap().links.get("builds");
                Ok(page(builds.and_then(Value::as_array).map_or(&[], Vec::as_slice), Value::clone, query))
            }
            ("GET", ["appPriceSchedules", id, "manualPrices"]) => Ok(self.prices(id, query)),
            ("GET", ["territories"]) => {
                let store = self.store.borrow();
                Ok(page(&store.all("territories").collect::<Vec<_>>(), |t| t.show(""), query))
            }
            ("GET", ["apps", id]) => {
                Ok((200, json!({ "data": self.store.borrow_mut().find("apps", id).unwrap().show("") })))
            }
            ("GET", [_, id, name]) => self.related(id, name, query),
            ("GET", _) => Err((404, "NOT_FOUND", path.to_owned())),
            _ => self.change(method, &parts, body),
        }
    }

    fn related(&self, id: &str, name: &str, query: &str) -> Result<(u16, Value), Refusal> {
        let ask =
            |name: &str| query.split('&').find_map(|q| q.strip_prefix(&format!("{name}="))).unwrap_or("");
        self.work();
        self.process();
        let mut store = self.store.borrow_mut();
        let Some((kind, back)) = Store::child(name) else { return Err((404, "NOT_FOUND", name.to_owned())) };
        let mut found: Vec<&mut Thing> =
            store.things.iter_mut().filter(|t| t.kind == kind && t.linked(back) == id).collect();
        let one = [
            "assetLibrary",
            "ageRatingDeclaration",
            "appStoreReviewDetail",
            "appStoreVersionPhasedRelease",
            "appPriceSchedule",
            "appAvailabilityV2",
        ];
        for (filter, attribute) in [
            ("filter[platform]", "platform"),
            ("filter[cfBundleVersion]", "cfBundleVersion"),
            ("filter[cfBundleShortVersionString]", "cfBundleShortVersionString"),
            ("filter[placementType]", "placementType"),
            ("filter[referenceName]", "referenceName"),
        ] {
            let want = ask(filter);
            found.retain(|t| want.is_empty() || want.split(',').any(|w| w == t.text(attribute)));
        }
        let country = ask("filter[territory]");
        found.retain(|t| country.is_empty() || t.linked("territory") == country);
        found.retain_mut(|t| {
            let hidden = t.unseen > 0;
            t.unseen = t.unseen.saturating_sub(1);
            !hidden
        });
        let show = |t: &&mut Thing| t.show(ask("include"));
        if one.contains(&name) {
            // Apple says "there is none" both ways.
            return match found.first() {
                Some(thing) => Ok((200, json!({ "data": show(thing) }))),
                None if name != "appStoreVersionPhasedRelease" => Err((404, "NOT_FOUND", name.to_owned())),
                None => Ok((200, json!({ "data": null }))),
            };
        }
        let (status, mut answer) = page(&found, show, query);
        // What was asked for comes along, once.
        if !ask("include").is_empty() {
            let links =
                answer["data"].as_array().unwrap().iter().filter_map(|t| t["relationships"].as_object());
            let mut ids: Vec<String> = links
                .flat_map(|r| r.values())
                .filter_map(|l| l["data"]["id"].as_str().map(str::to_owned))
                .collect();
            ids.sort();
            ids.dedup();
            let with = store.things.iter().filter(|t| ids.contains(&t.id));
            answer["included"] = with.map(|t| t.show("")).collect();
        }
        Ok((status, answer))
    }

    /// Notes every id of a request that is the neighbour's.
    fn trespass(&self, parts: &[&str], body: &Value, line: &str) {
        let text = format!("{} {body}", parts.join(" "));
        let words: Vec<&str> = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).collect();
        let store = self.store.borrow();
        for _ in store.things.iter().filter(|t| t.app == NEIGHBOUR && words.contains(&t.id.as_str())) {
            self.trespasses.borrow_mut().push(line.to_owned());
        }
    }
}

/// One page of a list. Small pages, so that following them is always tried.
fn page<T>(all: &[T], show: impl Fn(&T) -> Value, query: &str) -> (u16, Value) {
    const SIZE: usize = 2;
    let from: usize = query.split('&').find_map(|q| q.strip_prefix("cursor=")?.parse().ok()).unwrap_or(0);
    let base = query.split('&').filter(|q| !q.starts_with("cursor=")).collect::<Vec<_>>().join("&");
    let mut out = json!({ "data": all.iter().skip(from).take(SIZE).map(show).collect::<Vec<_>>(), "links": { "self": "x" } });
    out["meta"] = json!({ "paging": { "total": all.len(), "limit": SIZE } });
    if from + SIZE < all.len() {
        out["links"]["next"] = json!(format!("?{base}&cursor={}", from + SIZE));
    }
    (200, out)
}

impl Wire for Fake {
    fn send(&self, request: &Request) -> Sent {
        let rest = request.url.split_once("://").unwrap().1;
        let path = rest[rest.find('/').unwrap()..].replace("%5B", "[").replace("%5D", "]");
        let line = format!("{} {path}", request.method);
        self.arrive();
        let fault = self.planned(&line);
        match fault {
            Some(Fault::NotSent) => return Sent::NotSent("no connection".to_owned()),
            Some(Fault::LostBefore) => return Sent::Unknown("the connection was lost".to_owned()),
            _ => {}
        }
        self.log.borrow_mut().push(line.clone());
        let body = match &request.body {
            Body::Json(text) => serde_json::from_str(text).unwrap(),
            _ => Value::Null,
        };
        if let Some(Fault::Late(after)) = fault {
            self.late.borrow_mut().push((after, request.method.clone(), path, body));
            return Sent::Unknown("the connection was lost".to_owned());
        }
        let done = match fault {
            Some(Fault::Agreement) => Err((
                403,
                "FORBIDDEN.REQUIRED_AGREEMENTS_MISSING_OR_EXPIRED",
                "A required agreement".to_owned(),
            )),
            Some(Fault::Status(status)) => Err((status, "PLANNED", "as the test asked".to_owned())),
            _ if request.method == "PUT" => Ok(self.put(request)),
            _ if !signed::is_good(request) => Err((401, "NOT_AUTHORIZED", "the token".to_owned())),
            _ if request.method == "GET" => self.read(&path),
            _ => self.write(&request.method, &path, &body),
        };
        let (status, mut answer) = done.unwrap_or_else(|(status, code, detail)| {
            let error =
                json!({ "status": status.to_string(), "code": code, "title": code, "detail": detail });
            (status, json!({ "errors": [error] }))
        });
        if let Some(next) = answer["links"]["next"].as_str() {
            let here = request.url.split('?').next().unwrap();
            answer["links"]["next"] =
                json!(format!("{here}{}", next.replace('[', "%5B").replace(']', "%5D")));
        }
        if status < 300 && answer.get("data").is_some() && answer.get("links").is_none() {
            answer["links"] = json!({ "self": request.url });
        }
        if request.method != "PUT" {
            apple_file::check(&request.method, &path, &body, status, &answer, self.invented);
        }
        match fault {
            Some(Fault::Meanwhile) => shop::take_out(&mut self.store.borrow_mut(), store::OURS, "FRA"),
            Some(Fault::LostAfter) => return Sent::Unknown("the connection was lost".to_owned()),
            Some(Fault::DoneBut500) => return Sent::Answered(Answer { status: 500, ..Answer::default() }),
            _ => {}
        }
        let body = if answer.is_null() { String::new() } else { answer.to_string() };
        Sent::Answered(Answer { status, retry_after: (status == 429).then_some(0), body })
    }
}
