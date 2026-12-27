//! A practice copy of App Store Connect's API. It keeps what it is told, refuses what Apple refuses, takes time,
//! and loses connections when a test asks for it. It is ours, written from Apple's documentation, and checked
//! against Apple's own file by `apple_file` when that is at hand.

pub mod apple_file;
pub(crate) mod review;
pub(crate) mod rules;
pub mod shop;
pub mod store;
mod uploads;

use std::cell::RefCell;
use std::collections::HashSet;

use app_store::wire::{Answer, Body, Request, Sent, Wire};
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::pkcs8::EncodePrivateKey;
use serde_json::{Value, json};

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
    /// How many reads after a write still see everything as it was before.
    pub stale: u32,
    before: RefCell<Option<(u32, Store)>>,
    /// Each time something was sent to App Review: the version and its build.
    pub submitted: RefCell<Vec<String>>,
    /// Requests that are still on their way, with how many others come before each.
    late: RefCell<Vec<(u32, String, String, Value)>>,
    /// The last token that was good: checking a signature takes longer than all the rest.
    good: RefCell<String>,
}

/// The seed of the practice key. It opens nothing.
const SEED: [u8; 32] = [7; 32];

/// The practice key as Apple's file would hold it.
pub fn key() -> String {
    let secret = p256::SecretKey::from_slice(&SEED).unwrap();
    secret.to_pkcs8_pem(p256::pkcs8::LineEnding::LF).unwrap().to_string()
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
        Fake {
            store: RefCell::new(account()),
            faults: RefCell::default(),
            log: RefCell::default(),
            trespasses: RefCell::default(),
            parts: RefCell::default(),
            slow: 1,
            lag: 0,
            refuses: None,
            mangle: None,
            lenient: false,
            stale: 0,
            before: RefCell::default(),
            submitted: RefCell::default(),
            late: RefCell::default(),
            good: RefCell::default(),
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

    /// Lets everything arrive that is still on its way.
    pub fn settle(&self) {
        while !self.late.borrow().is_empty() {
            self.arrive();
        }
    }

    /// A read, perhaps of how things were.
    fn read(&self, path: &str) -> Result<(u16, Value), Refusal> {
        let Some((left, old)) = self.before.take().filter(|b| b.0 > 0) else {
            return self.handle("GET", path, &Value::Null);
        };
        let now = self.store.replace(old);
        let answer = self.handle("GET", path, &Value::Null);
        self.before.replace(Some((left - 1, self.store.replace(now))));
        answer
    }

    fn write(&self, method: &str, path: &str, body: &Value) -> Result<(u16, Value), Refusal> {
        let before = (self.stale > 0).then(|| (self.stale, self.store.borrow().clone()));
        let answer = self.handle(method, path, body)?;
        self.before.replace(before);
        Ok(answer)
    }

    /// Lets those arrive whose time has come.
    fn arrive(&self) {
        let mut late = self.late.take();
        late.iter_mut().for_each(|l| l.0 = l.0.saturating_sub(1));
        let (now, later) = late.into_iter().partition(|l| l.0 == 0);
        self.late.replace(later);
        let now: Vec<(u32, String, String, Value)> = now;
        for (_, method, path, body) in now {
            // Nobody hears the answer.
            let _ = self.write(&method, &path, &body);
        }
    }

    /// Checks the token as Apple does.
    fn signed_in(&self, request: &Request) -> bool {
        let bearer = request.headers.iter().find(|(n, _)| n == "Authorization");
        let Some(token) = bearer.and_then(|(_, v)| v.strip_prefix("Bearer ")) else { return false };
        if *self.good.borrow() == token {
            return true;
        }
        let Some((text, signature)) = token.rsplit_once('.') else { return false };
        let signature = Signature::from_slice(&unbase64(signature)).unwrap();
        let known = VerifyingKey::from(&SigningKey::from_slice(&SEED).unwrap());
        let claims: Value = serde_json::from_slice(&unbase64(text.split_once('.').unwrap().1)).unwrap();
        let life = claims["exp"].as_u64().unwrap() - claims["iat"].as_u64().unwrap();
        let good = known.verify(text.as_bytes(), &signature).is_ok()
            && life <= 20 * 60
            && claims["aud"] == "appstoreconnect-v1"
            && claims["iss"] == "issuer-1";
        if good {
            self.good.replace(token.to_owned());
        }
        good
    }

    fn put(&self, request: &Request) -> (u16, Value) {
        assert!(
            !request.headers.iter().any(|(n, _)| n == "Authorization"),
            "the token went to the file store"
        );
        let Body::Part { file, offset, length } = &request.body else { return (400, Value::Null) };
        assert!(std::fs::metadata(file).unwrap().len() >= offset + length);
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
                Ok(page(store.all("apps").filter(like).map(|t| t.show("")).collect(), query))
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
                Ok(page(asked.map(|t| t.show("")).collect(), query))
            }
            ("GET", ["appStoreVersions", id, "build"]) => {
                let mut store = self.store.borrow_mut();
                let build = store.find("appStoreVersions", id).unwrap().linked("build").to_owned();
                Ok((200, json!({ "data": store.find("builds", &build).map(|b| b.show("")) })))
            }
            ("GET", ["betaGroups", id, "relationships", "builds"]) => {
                let mut store = self.store.borrow_mut();
                let builds = store.find("betaGroups", id).unwrap().links.get("builds").cloned();
                Ok(page(builds.and_then(|b| b.as_array().cloned()).unwrap_or_default(), query))
            }
            ("GET", ["appPriceSchedules", id, "manualPrices"]) => Ok(self.prices(id, query)),
            ("GET", ["territories"]) => {
                let store = self.store.borrow();
                Ok(page(store.all("territories").map(|t| t.show("")).collect(), query))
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
        let mut found = self.store.borrow().under(id, name);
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
        let mut store = self.store.borrow_mut();
        found.retain(|t| {
            let kept = store.find(&t.kind, &t.id).unwrap();
            let hidden = kept.unseen > 0;
            kept.unseen = kept.unseen.saturating_sub(1);
            !hidden
        });
        let shown: Vec<Value> = found.iter().map(|t| t.show(ask("include"))).collect();
        if one.contains(&name) {
            // Apple says "there is none" both ways.
            return match shown.into_iter().next() {
                Some(thing) => Ok((200, json!({ "data": thing }))),
                None if name != "appStoreVersionPhasedRelease" => Err((404, "NOT_FOUND", name.to_owned())),
                None => Ok((200, json!({ "data": null }))),
            };
        }
        Ok(page(shown, query))
    }

    /// Notes every id of a request that is the neighbour's.
    fn trespass(&self, parts: &[&str], body: &Value, line: &str) {
        let text = format!("{} {body}", parts.join(" "));
        let words: HashSet<&str> = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).collect();
        let store = self.store.borrow();
        for _ in store.things.iter().filter(|t| t.app == NEIGHBOUR && words.contains(t.id.as_str())) {
            self.trespasses.borrow_mut().push(line.to_owned());
        }
    }
}

/// One page of a list. Small pages, so that following them is always tried.
fn page(all: Vec<Value>, query: &str) -> (u16, Value) {
    const SIZE: usize = 2;
    let from: usize = query.split('&').find_map(|q| q.strip_prefix("cursor=")?.parse().ok()).unwrap_or(0);
    let base = query.split('&').filter(|q| !q.starts_with("cursor=")).collect::<Vec<_>>().join("&");
    let mut out =
        json!({ "data": all.iter().skip(from).take(SIZE).collect::<Vec<_>>(), "links": { "self": "x" } });
    out["meta"] = json!({ "paging": { "total": all.len(), "limit": SIZE } });
    if from + SIZE < all.len() {
        out["links"]["next"] = json!(format!("?{base}&cursor={}", from + SIZE));
    }
    (200, out)
}

fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'-' => 62,
        _ => 63,
    };
    let bits: String = text.bytes().map(|c| format!("{:06b}", value(c))).collect();
    bits.as_bytes().chunks_exact(8).map(|b| b.iter().fold(0, |n, d| n << 1 | (d - b'0'))).collect()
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
            _ if !self.signed_in(request) => Err((401, "NOT_AUTHORIZED", "the token".to_owned())),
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
            apple_file::check(&request.method, &path, &body, status, &answer);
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
