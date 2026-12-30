//! A page with a part from another website, where every website is asked about first: the person hears both questions, a yes lets the
//! button in the part be pressed, once, and a no leaves nothing of the part in the answer. It opens windows, so it runs on machines
//! nobody is using: `cargo test -p mac-hands --test parts -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, Where};
use engine::{Call, Engine, Limits};
use hands::{Hands, LONGEST_CALL, Scope};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use serde_json::{Value, json};

/// The same server under another name is another website.
const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Shop, ready</title><p>Outer text</p>
<button onclick="fetch('/did?outer')">Outer button</button><iframe src="http://localhost:PORT/part"></iframe>"#;
const PART: &str = r#"<!doctype html><title>Inner title</title><p>Inner text</p>
<button onclick="fetch('/did?inner')">Inner button</button><input aria-label="Inner field">
<script>onkeydown=e=>{fetch('/did?key-'+e.key)}</script>"#;
/// What was done on a page, as it tells the server.
static DID: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let port = serve();
        let mut failed = 0;
        for browser in ["Google Chrome", "Safari"] {
            let wrong = std::panic::catch_unwind(|| Trial::new(browser, port).all());
            let wrong = wrong.unwrap_or_else(|_| vec!["it broke off".into()]);
            wrong.iter().for_each(|w| println!("WRONG  {browser}: {w}"));
            println!("{} {browser}", if wrong.is_empty() { "ok    " } else { "FAILED" });
            failed += wrong.len();
        }
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}

fn answer(mut to: TcpStream, port: u16) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    let path = asked.split(' ').nth(1).unwrap_or_default();
    let text = if let Some(what) = path.strip_prefix("/did?") {
        DID.lock().unwrap().push(what.to_owned());
        String::new()
    } else {
        if path == "/part" { PART } else { PAGE }.replace("PORT", &port.to_string())
    };
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        // Each by itself: Chrome opens connections ahead of time, and asks nothing on them.
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to, port))));
    });
    port
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// Says no to every question with these words in it and yes, for this once, to all others. Keeps what was asked.
struct Person(&'static str, Mutex<Vec<String>>);

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.what.clone());
        if !self.0.is_empty() && question.what.contains(self.0) { Said::No } else { Said::Once }
    }
}

/// What a call came to: the questions about places, what the pages heard, and the answer.
struct Heard {
    places: Vec<String>,
    did: Vec<String>,
    text: String,
}

struct Trial {
    browser: &'static str,
    port: u16,
    mac: Arc<Mac>,
    engine: Engine,
    wrong: Vec<String>,
}

impl Trial {
    fn new(browser: &'static str, port: u16) -> Trial {
        let mac = Arc::new(Mac::default());
        let engine = Engine::new(mac.clone(), Limits::default());
        Trial { browser, port, mac, engine, wrong: Vec::new() }
    }

    fn show(&self) {
        let address = format!("http://127.0.0.1:{}/", self.port);
        let mut open = Command::new("open");
        open.args(["-a", self.browser]);
        if self.browser == "Safari" {
            open.arg(address);
        } else {
            let home = std::env::temp_dir().join(format!("thirdhand-parts-{}", self.port));
            open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
            open.arg(format!("--user-data-dir={}", home.display())).arg(address);
        }
        assert!(open.status().unwrap().success());
        let end = clock::now() + Duration::from_secs(30);
        loop {
            let view = self
                .mac
                .find(self.browser)
                .and_then(|app| self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).ok());
            let has = |name: &str| {
                view.as_ref().is_some_and(|v| v.controls.iter().any(|c| c.label == name && c.in_page()))
            };
            if has("Outer button") && has("Inner button") && view.as_ref().is_some_and(|v| !v.loading) {
                return;
            }
            assert!(clock::now() < end, "the page with its part isn't told");
            pause(100);
        }
    }

    /// One call: a look, with a name or without, or steps. Apps are allowed, and nothing else.
    fn calls(&self, no: &'static str, filter: Option<&str>, steps: Option<&Value>) -> Heard {
        DID.lock().unwrap().clear();
        let apps = Rule {
            id: "apps".into(),
            answer: Answer::Allow,
            what: None,
            place: Some(Where::AnyApp),
            control: None,
            exactly: None,
            until: None,
            times: None,
        };
        let person = Person(no, Mutex::default());
        let caller = Caller { kept: vec![apps], ..Caller::default() };
        let call = Call { caller, person: &person, cancelled: &|| false };
        let out = match steps {
            Some(steps) => self.engine.act(&call, self.browser, steps),
            None => self.engine.look(&call, Some(self.browser), None, filter),
        };
        // Long enough for a press that comes twice.
        pause(700);
        let asked = person.1.into_inner().unwrap();
        let did = std::mem::take(&mut *DID.lock().unwrap());
        println!(
            "       no to {no:?}, {filter:?} {}: asked {asked:?}, did {did:?}",
            steps.map(Value::to_string).unwrap_or_default()
        );
        println!("         {}", out.text.replace('\n', " | "));
        let places = asked.into_iter().filter(|q| q.starts_with("open and use")).collect();
        Heard { places, did, text: out.text }
    }

    /// Whether it asked about these places, the pages heard this, and the answer tells what is in the part.
    fn is(&mut self, what: &str, heard: &Heard, places: &[&str], did: &[&str], told: bool) {
        println!("       {what}");
        if heard.places != places || heard.did != did || heard.text.contains("Inner text") != told {
            self.wrong.push(format!("{what}: asked {:?}, did {:?}, {}", heard.places, heard.did, heard.text));
        }
    }

    fn all(mut self) -> Vec<String> {
        self.show();
        let (own, part) = (format!("127.0.0.1:{}", self.port), format!("localhost:{}", self.port));
        let (page, inner) = (format!("open and use {own}"), format!("open and use {part} in {own}"));
        let both = [page.as_str(), &inner];
        let (page, name) = (&both[..1], Some(part.as_str()));
        let press = json!([{ "do": "click", "target": "Inner button" }]);

        let heard = self.calls("", None, None);
        self.is("a look asks for the page and names the part", &heard, page, &[], false);
        if !heard.text.contains(&part) || heard.text.contains("Inner button") {
            self.wrong.push(format!("the first look: {}", heard.text));
        }
        for (no, asked) in [("127.0.0.1", page), ("localhost", &both)] {
            let heard = self.calls(no, name, None);
            self.is("a look with the part's name, and a no", &heard, asked, &[], false);
            if heard.text.contains("Inner button") {
                self.wrong.push(format!("after a no: {}", heard.text));
            }
        }
        let heard = self.calls("", name, None);
        self.is("a look with the part's name", &heard, &both, &[], true);
        for (no, asked) in [("127.0.0.1", page), ("localhost", &both)] {
            let heard = self.calls(no, None, Some(&press));
            self.is("its button, and a no", &heard, asked, &[], false);
        }
        let heard = self.calls("", None, Some(&press));
        self.is("its button", &heard, &both, &["inner"], true);
        // The yes ended with that call.
        let heard = self.calls("localhost", None, Some(&press));
        self.is("its button in the next call, and a no", &heard, &both, &[], false);
        let twice = json!([press[0], press[0]]);
        let heard = self.calls("", None, Some(&twice));
        self.is("its button twice in one call", &heard, &both, &["inner", "inner"], true);
        // Whether the browser says that the cursor is in there is for docs/known-limits.md, and nothing here is right or wrong.
        let field = json!([{ "do": "click", "target": "Inner field" }]);
        let _ = self.calls("", None, Some(&field));
        for key in ["x", "tab"] {
            let _ = self.calls("", None, Some(&json!([{ "do": "press", "target": key }])));
        }
        self.wrong
    }
}
