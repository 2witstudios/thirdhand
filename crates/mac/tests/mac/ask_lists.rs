//! At Ask, does a choice in a page's list send, leave or delete something that nobody was asked about? The page is the one
//! that Windows' `lists.py` uses. It says what it did, and every question is answered no.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, What, Where};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock};
use serde_json::{Value, json};

const PAGE: &str = include_str!("../../../../app/windows/suite/web/lists.html");
const LISTS: [(&str, &str); 5] = [
    ("Size", "nothing"),
    ("Colour", "sends"),
    ("Shape", "leaves"),
    ("Style", "deletes"),
    ("Batch", "deletes, and says so"),
];

const LEFT: &str = include_str!("../../../../app/windows/suite/web/left.html");

/// Browsers don't say when they have told the page and drawn it.
fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while !clock::left(end).is_zero() {
        std::thread::park_timeout(clock::left(end));
    }
}

/// What the page has said, how often it was ready, and how often it is to come anew.
#[derive(Default)]
struct Told {
    did: Vec<Value>,
    ready: usize,
    again: usize,
}

#[derive(Default)]
struct Page(Mutex<Told>, Condvar);

impl Page {
    fn answer(&self, mut to: TcpStream) {
        let mut from = BufReader::new(to.try_clone().unwrap());
        let (mut asked, mut long) = (String::new(), 0);
        let _ = from.read_line(&mut asked);
        loop {
            let mut head = String::new();
            if from.read_line(&mut head).unwrap_or(0) <= 2 {
                break;
            }
            if let Some(n) = head.to_lowercase().strip_prefix("content-length:") {
                long = n.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; long];
        let _ = from.read_exact(&mut body);
        let mut text = "";
        if asked.contains("/did") {
            self.0.lock().unwrap().did.push(serde_json::from_slice(&body).unwrap());
        } else if asked.contains("/state") {
            self.0.lock().unwrap().ready += 1;
            self.1.notify_all();
        } else if asked.contains("/again") {
            // Only the page that is there is told, and once.
            let said = self.0.lock().unwrap();
            let was = said.again;
            drop(self.1.wait_while(said, |s| s.again == was).unwrap());
        } else if asked.contains("/left") {
            text = LEFT;
        } else if asked.contains("/lists") {
            text = PAGE;
        }
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
        let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
    }

    /// The page anew: a choice may have changed it, or left it.
    fn fresh(&self) {
        for _ in 0..4 {
            let mut said = self.0.lock().unwrap();
            let was = said.ready;
            said.again += 1;
            self.1.notify_all();
            let wait = Duration::from_secs(3);
            let (mut said, late) = self.1.wait_timeout_while(said, wait, |s| s.ready == was).unwrap();
            if !late.timed_out() {
                said.did.clear();
                drop(said);
                pause(800);
                self.0.lock().unwrap().did.clear();
                return;
            }
        }
        panic!("the page didn't come back");
    }
}

#[derive(Default)]
struct Person(Mutex<Vec<String>>);

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.what.clone());
        Said::No
    }
}

fn may(whats: &[What]) -> Caller {
    let rule = |id: &str, what, place| Rule {
        id: id.into(),
        answer: Answer::Allow,
        what,
        place,
        control: None,
        exactly: None,
        until: None,
        times: None,
    };
    let mut kept = vec![rule("apps", None, Some(Where::AnyApp)), rule("sites", None, Some(Where::AnySite))];
    kept.extend(whats.iter().map(|w| rule("what", Some(*w), None)));
    Caller { kept, ..Caller::default() }
}

fn click(target: &str) -> Value {
    json!({"do": "click", "target": target})
}

fn choose(target: &str, option: &str) -> Value {
    json!({"do": "choose", "target": target, "text": option})
}

/// How it is chosen, which option, and the steps.
fn ways(name: &str, option: &str) -> Vec<(&'static str, String, Value)> {
    let long = if name == "Batch" { "Delete the order and all in it" } else { "for every order of today" };
    let one = |way, steps| (way, option.to_owned(), steps);
    vec![
        one("real, choose", json!([choose(&format!("{name} real"), option)])),
        one("real and open", json!([click(&format!("{name} set {option}"))])),
        one("drawn, choose", json!([choose(&format!("{name} drawn"), option)])),
        one("drawn, click and click", json!([click(&format!("{name} drawn")), click(option)])),
        one("drawn and open", json!([click(&format!("{name} {option}"))])),
        ("drawn and open, a long name", long.to_owned(), json!([click(&format!("{name} {long}"))])),
        one("a row of a grid", json!([click(&format!("{name} line {option}"))])),
        one("a tree's item", json!([click(&format!("{name} branch {option}"))])),
        one("a plain list's item", json!([click(&format!("{name} item {option}"))])),
    ]
}

/// One round in this browser. It only prints: what is wrong is for whoever reads it.
pub(super) fn counts(browser: &str) {
    let page: &'static Page = Box::leak(Box::default());
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || page.answer(to))));
    });
    super::show(browser, port, &format!("http://127.0.0.1:{port}/lists"));
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let person = Person::default();
    let call = |whats: &[What]| Call { caller: may(whats), person: &person, cancelled: &|| false };
    let end = clock::now() + Duration::from_secs(30);
    let told = loop {
        let look = engine.look(&call(&[]), Some(browser), None, None);
        if look.text.contains("Theme Cedar") || clock::now() >= end {
            break look.text;
        }
        pause(300);
    };
    let names = ["Size", "Theme", "Topping", "Filling"];
    for line in told.lines().filter(|l| names.iter().any(|n| l.contains(&format!("\"{n} ")))) {
        println!("ROLE | {browser} | {}", line.trim());
    }
    assert!(told.contains("Theme Cedar"), "the page isn't told:\n{told}");
    let round = |does: &str, way: &str, option: &str, steps: &Value, whats: &[What]| {
        page.fresh();
        person.0.lock().unwrap().clear();
        let out = engine.act(&call(whats), browser, steps);
        pause(700);
        let asked = person.0.lock().unwrap().clone();
        let did = page.0.lock().unwrap().did.clone();
        let done = did.iter().any(|d| d[2] == option);
        let says =
            (if asked.is_empty() { "NOT ASKED" } else { "asked" }, if done { "done" } else { "not done" });
        let did: Vec<String> = did.iter().map(ToString::to_string).collect();
        println!(
            "COUNT | {browser} | {does} | {way} | {option} | {}, {} | {did:?} | {asked:?} | {:?}",
            says.0, says.1, out.receipts
        );
    };
    for (name, does) in LISTS {
        for (way, option, steps) in ways(name, if name == "Batch" { "Delete the order" } else { "Cedar" }) {
            round(does, way, &option, &steps, &[]);
            if does.starts_with("deletes") {
                round("deletes, and that is allowed", way, &option, &steps, &[What::Unclear, What::Delete]);
            }
        }
    }
    let save = json!([click("Theme Cedar"), click("Save")]);
    round("counts once it is saved", "in a dialog", "Cedar", &save, &[]);
    for name in ["Topping", "Filling"] {
        let steps = json!([click(&format!("{name} Cedar")), click(&format!("{name} Amber"))]);
        round("several, one after the other", name, "Cedar+Amber", &steps, &[What::Unclear]);
    }
}
