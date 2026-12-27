//! Apple's API: signs in, waits when asked to, and never sends a write twice without knowing.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use serde_json::Value;

use crate::bounds::{Bounds, STORE, SUBMIT};
use crate::secrets::{Key, Secrets};
use crate::trouble::Trouble;
use crate::wire::{Answer, Body, Request, Sent, Wire, json};

/// Where Apple answers.
pub const APPLE: &str = "https://api.appstoreconnect.apple.com";
/// A token is renewed after this many seconds, well before it ends.
const RENEW: u64 = 10 * 60;

/// How long to wait. A test waits hardly at all.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// Before looking again at something Apple is working on, or trying again.
    pub look: Duration,
    /// After "too many requests", when Apple doesn't say how long.
    pub limited: Duration,
    /// How often to try.
    pub tries: u32,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace { look: Duration::from_secs(5), limited: Duration::from_secs(60), tries: 6 }
    }
}

/// One app at Apple.
pub struct Apple<'a> {
    wire: &'a dyn Wire,
    base: String,
    key: Key,
    /// How long to wait.
    pub pace: Pace,
    token: RefCell<Option<(String, u64)>>,
    /// Shared with whatever prints, so that a new token is hidden too.
    secrets: &'a RefCell<Secrets>,
    bounds: RefCell<Bounds>,
    writes: Cell<u32>,
}

impl std::fmt::Debug for Apple<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Apple({})", self.base)
    }
}

impl<'a> Apple<'a> {
    /// Nothing is sent yet, and until `open` nothing but the search for the app can be.
    pub fn new(
        wire: &'a dyn Wire,
        base: &str,
        key: Key,
        pace: Pace,
        secrets: &'a RefCell<Secrets>,
    ) -> Apple<'a> {
        let (token, bounds, writes) = Default::default();
        Apple { wire, base: base.to_owned(), key, pace, token, secrets, bounds, writes }
    }

    /// Finds the app with exactly this bundle ID, and from then on touches only that.
    pub fn open(&self, bundle_id: &str, apple_id: Option<&str>) -> Result<Value, Trouble> {
        let found = self.list(&format!("/v1/apps?filter[bundleId]={}", encode(bundle_id)))?;
        // Apple's filter also finds bundle IDs that only begin like this one.
        let app = found.into_iter().find(|a| a["attributes"]["bundleId"] == bundle_id).ok_or_else(|| {
            Trouble::Person(format!(
                "App Store Connect has no app with the bundle ID {bundle_id} that this key can see. \
                 Create it on the website (Apps, +, New App), or check the bundle ID"
            ))
        })?;
        let id = app["id"].as_str().unwrap_or("");
        if apple_id.is_some_and(|a| a != id) {
            return Err(Trouble::OutOfBounds(format!(
                "{bundle_id} is app {id} at Apple, not the brief's apple_id"
            )));
        }
        self.bounds.replace(Bounds::new(id));
        Ok(app)
    }

    /// From now on price, countries and content rights can be written too. Only `store` says this.
    pub(crate) fn may_change_store(&self) {
        self.bounds.borrow_mut().open(STORE);
    }

    /// From now on a version can be submitted for review. Only `submit` says this.
    pub(crate) fn may_submit(&self) {
        self.bounds.borrow_mut().open(SUBMIT);
    }

    /// For sealing what this tool wrote. It doesn't give the key away.
    pub(crate) fn seal(&self) -> [u8; 32] {
        self.key.seal()
    }

    /// The same value without any secret, however deep in it.
    pub(crate) fn hidden(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.secrets.borrow().hide(text)),
            Value::Array(all) => all.iter().map(|v| self.hidden(v)).collect(),
            other => other.clone(),
        }
    }

    /// Something Apple said that may not be shown.
    pub fn keep_secret(&self, value: &Value) {
        self.secrets.borrow_mut().add(value.as_str().unwrap_or(""));
    }

    /// How many requests changed something, or may have.
    pub fn writes(&self) -> u32 {
        self.writes.get()
    }

    /// One thing. Null when there is none, which Apple says in two ways.
    pub fn read(&self, path: &str) -> Result<Value, Trouble> {
        Ok(self.call("GET", path, &Value::Null, true)?["data"].take())
    }

    /// All of a list, page by page.
    pub fn list(&self, path: &str) -> Result<Vec<Value>, Trouble> {
        Ok(self.list_with(path)?.0)
    }

    /// All of a list, and what came with it because the path asked to include it.
    pub fn list_with(&self, path: &str) -> Result<(Vec<Value>, Vec<Value>), Trouble> {
        let (mut all, mut with) = (Vec::new(), Vec::new());
        let mut next = format!("{path}{}limit=200", if path.contains('?') { "&" } else { "?" });
        loop {
            let mut page = self.call("GET", &next, &Value::Null, false)?;
            if let Value::Array(items) = page["data"].take() {
                all.extend(items);
            }
            if let Value::Array(items) = page["included"].take() {
                with.extend(items);
            }
            match page["links"]["next"].as_str() {
                Some(url) => match url.strip_prefix(self.base.as_str()) {
                    Some(path) => next = decode(path),
                    None => return Err(Trouble::OutOfBounds("a next page at another address".to_owned())),
                },
                None => return Ok((all, with)),
            }
        }
    }

    /// Changes something. `Unknown` means: look before doing it again.
    pub fn write(&self, method: &str, path: &str, body: &Value) -> Result<Value, Trouble> {
        self.call(method, path, body, false)
    }

    /// Sends part of a file to an address Apple gave for it. Sending the same part again changes nothing.
    pub fn put(
        &self,
        method: &str,
        url: &str,
        headers: Vec<(String, String)>,
        body: Body,
    ) -> Result<(), Trouble> {
        let request = Request { method: method.to_owned(), url: url.to_owned(), headers, body };
        let mut last = String::new();
        for _ in 0..self.pace.tries {
            match self.wire.send(&request) {
                Sent::Answered(a) if (200..300).contains(&a.status) => return Ok(()),
                Sent::Answered(a) => last = format!("status {}", a.status),
                Sent::NotSent(e) | Sent::Unknown(e) => last = e,
            }
            std::thread::sleep(self.pace.look);
        }
        // The address is as good as a key until it ends, so it isn't said.
        Err(Trouble::Failed(format!("a part of the file didn't get to Apple: {last}")))
    }

    fn call(&self, method: &str, path: &str, body: &Value, may_be_missing: bool) -> Result<Value, Trouble> {
        self.bounds.borrow().check(method, path, body)?;
        let reading = method == "GET";
        let what = format!("{method} {}", path.split('?').next().unwrap_or(path));
        if !reading {
            self.writes.set(self.writes.get() + 1);
        }
        let (mut renewed, mut missing) = (false, false);
        let mut last = String::new();
        for _ in 0..self.pace.tries {
            let mut pause = self.pace.look;
            match self.wire.send(&self.request(method, path, body)) {
                Sent::NotSent(e) => last = e,
                Sent::Unknown(e) if reading => last = e,
                Sent::Unknown(e) => return Err(Trouble::Unknown(format!("{what}: {e}"))),
                Sent::Answered(answer) => match answer.status {
                    200..300 => {
                        let said = json(&answer);
                        if !said.is_null() || answer.body.trim().is_empty() {
                            self.bounds.borrow_mut().learn(&said);
                            return Ok(said);
                        }
                        last = "the answer was cut off".to_owned();
                        if !reading {
                            return Err(Trouble::Unknown(format!("{what}: {last}")));
                        }
                    }
                    401 if !renewed => {
                        renewed = true;
                        self.token.replace(None);
                        continue;
                    }
                    429 => {
                        last = "Apple's limit on requests is used up for now".to_owned();
                        pause = answer.retry_after.map_or(self.pace.limited, Duration::from_secs);
                    }
                    // Apple is known to say "not found" for a moment about things that are there.
                    404 if may_be_missing && missing => return Ok(Value::Null),
                    404 if may_be_missing => missing = true,
                    404 | 500.. if reading => last = format!("Apple answered {}", answer.status),
                    500.. => {
                        return Err(Trouble::Unknown(format!("{what}: Apple answered {}", answer.status)));
                    }
                    _ => return Err(refusal(&what, &answer)),
                },
            }
            std::thread::sleep(pause);
        }
        Err(Trouble::Failed(format!("{what}: {last}. Gave up after {} tries", self.pace.tries)))
    }

    fn request(&self, method: &str, path: &str, body: &Value) -> Request {
        let mut headers = vec![("Authorization".to_owned(), format!("Bearer {}", self.token()))];
        let body = if body.is_null() {
            Body::None
        } else {
            headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
            Body::Json(body.to_string())
        };
        let path = path.replace('[', "%5B").replace(']', "%5D");
        Request { method: method.to_owned(), url: format!("{}{path}", self.base), headers, body }
    }

    fn token(&self) -> String {
        let now = crate::moment::now();
        let mut kept = self.token.borrow_mut();
        match &*kept {
            Some((token, since)) if now < since + RENEW => token.clone(),
            _ => {
                let token = self.key.token(now);
                self.secrets.borrow_mut().add(&token);
                *kept = Some((token.clone(), now));
                token
            }
        }
    }
}

/// Who has to do what about a "no".
fn refusal(what: &str, answer: &Answer) -> Trouble {
    let said = json(answer);
    let errors = said["errors"].as_array().cloned().unwrap_or_default();
    let has = |part: &str| errors.iter().any(|e| e["code"].as_str().unwrap_or("").contains(part));
    let mut words: Vec<String> = Vec::new();
    // For a submission, the reasons themselves are inside.
    let inside = errors.iter().filter_map(|e| e["meta"]["associatedErrors"].as_object());
    let inside = inside.flat_map(|a| a.values()).filter_map(Value::as_array).flatten();
    for e in errors.iter().chain(inside) {
        let text = |name: &str| e[name].as_str().unwrap_or("").to_owned();
        let place = e["source"]["pointer"].as_str().map(|p| format!(" ({p})")).unwrap_or_default();
        words.push(format!("{}{place} [{}]", text("detail"), text("code")));
    }
    let words = if words.is_empty() { format!("status {}", answer.status) } else { words.join("; ") };
    match answer.status {
        403 if has("REQUIRED_AGREEMENTS") => Trouble::Person(format!(
            "an agreement with Apple is missing or has run out. The Account Holder has to accept it on \
             App Store Connect, under Business. Apple says: {words}"
        )),
        401 => Trouble::Person(format!(
            "Apple doesn't accept this key. Is it revoked, or are the ids wrong? {words}"
        )),
        403 => {
            Trouble::Person(format!("this key's role isn't enough for {what}. It needs App Manager. {words}"))
        }
        _ => Trouble::Refused(format!("{what}: {words}")),
    }
}

/// Makes a value fit for an address.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~,".contains(&b) {
            out.push(char::from(b));
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// Apple's own links write `[` and `]` as `%5B` and `%5D`; the rules in `bounds` read them plain.
fn decode(path: &str) -> String {
    path.replace("%5B", "[").replace("%5D", "]").replace("%5b", "[").replace("%5d", "]")
}
