//! A question at the person's phones and in the window at once: what it says, who may answer, and whose turn it is. The
//! cipher is made up; what goes back and forth is tested in the crate `asking`.
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "../../asking/tests/made_up/cipher.rs"]
mod cipher;
mod common;

use std::io::BufReader;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use asking::Crypto;
use cipher::{Fake, decoded, heard, key, signs};
use common::asking::{NO, NOTHING, arguments, risky};
use common::mute::{pause, until};
use common::{Client, Desk, Friend, Paced, Person, TheirWindow, has, read};
use engine::guard::{Question, Said};
use engine::{Engine, Limits};
use hands::fake::apps;
use serde_json::{Value, json};
use server::link::{self, Want};
use server::{Host, Signs, Window};

const ENDED: &str = "notifications/dev.thirdhand/ended";
const BUSY: &str = "Another question to the person is open, so this step couldn't be asked about. It wasn't done. \
    Try again once that one is over. It can take 10 minutes or more.";
const LOCKED: &str = "The computer was locked before this could be done";

/// The computer with the window that phones answer beside.
struct Pc {
    window: TheirWindow,
    here: Arc<Here>,
}

#[derive(Default)]
struct Here {
    locked: AtomicBool,
    /// What stood in the window beside the phones, and how many stand there now.
    shown: Mutex<Vec<String>>,
    open: AtomicUsize,
}

impl Crypto for Pc {
    fn random(&self) -> Option<[u8; 32]> {
        Fake.random()
    }
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        Fake.hash(of)
    }
    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
        Fake.signed(key, hash, signature)
    }
}

impl Signs for Pc {
    fn computer(&self) -> String {
        "p".repeat(63)
    }
    fn locked(&self) -> bool {
        self.here.locked.load(SeqCst)
    }
    fn ask(&self, question: &Question, words: &str, over: &dyn Fn() -> bool) -> Said {
        self.here.shown.lock().unwrap().push(words.to_owned());
        self.here.open.fetch_add(1, SeqCst);
        let said = self.window.ask(question, over);
        self.here.open.fetch_sub(1, SeqCst);
        said
    }
}

impl Window for Pc {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        self.window.ask(question, over)
    }
    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
        self.window.confirm(heading, words, over)
    }
    fn signs(&self) -> Option<&dyn Signs> {
        Some(self)
    }
}

/// Nobody is at the window, and the phones 1 and 2 are connected.
fn pc(most: u64) -> (Desk, Arc<Here>) {
    // Two agents in one app take turns there, before anyone is asked.
    let mut other = apps::form(2);
    (other.app.name, other.app.key) = ("Other".to_owned(), "other".to_owned());
    let mut desk = Desk::new(vec![apps::form(1), other]);
    let here = Arc::new(Here::default());
    let Desk { fake, person, note, .. } = &desk;
    let window = Pc { window: TheirWindow(Arc::clone(person)), here: Arc::clone(&here) };
    let paced = Paced(Arc::clone(fake), Arc::clone(&person.pace));
    let engine = Engine::new(Arc::new(paced), Limits::default());
    let host = Host::new(engine, Box::new(window), Box::new(Friend), note.clone());
    let most = Duration::from_millis(most);
    desk.host = Arc::new(host.waiting_at_most(most, most));
    desk.person.away.store(true, SeqCst);
    assert!(desk.host.connect(key(1)) && desk.host.connect(key(2)));
    (desk, here)
}

fn reaches_phones(desk: &Desk) -> Client {
    let mut c = desk.client();
    c.can = json!({"elicitation": {}, "extensions": {"dev.purepoint/signed-question": {}}});
    c
}

struct Asked {
    state: Value,
    text: String,
    question: Value,
}

impl Asked {
    fn of(answer: &Value) -> Asked {
        let result = &answer["result"];
        let meta = &result["inputRequests"]["allow"]["params"]["_meta"];
        let text = meta["dev.thirdhand/question"].as_str().unwrap_or_else(|| panic!("{answer}")).to_owned();
        let question = serde_json::from_slice(&decoded(&text)).unwrap();
        Asked { state: result["requestState"].clone(), text, question }
    }

    /// Sends the call again with this answer.
    fn back(&self, c: &mut Client, steps: Value, answer: Value) -> u64 {
        let arguments = json!({"app": "Form", "steps": steps});
        let more = json!({"name": "act", "arguments": arguments, "requestState": self.state,
            "inputResponses": {"allow": answer}});
        c.post("tools/call", more)
    }

    fn yes(&self) -> Value {
        signs(&self.text, 1)
    }

    fn is_told(&self, c: &mut Client, how: &str) {
        let news = c.any(common::LONG).unwrap();
        let params = json!({"id": self.question["id"], "how": how});
        assert_eq!((&news["method"], &news["params"]), (&json!(ENDED), &params), "{news}");
    }
}

fn asks(c: &mut Client) -> Asked {
    Asked::of(&c.ask("tools/call", json!({"name": "act", "arguments": arguments()})))
}

/// Whether somebody else's step in another app is asked about, and not refused.
fn may_ask(desk: &Desk) -> bool {
    let call = json!({"name": "act", "arguments": {"app": "Other", "steps": risky()}});
    let answer = reaches_phones(desk).ask("tools/call", call);
    let asked = answer["result"]["resultType"] == "input_required";
    if !asked {
        has(&read(&answer).1, BUSY);
    }
    asked
}

/// Answers in the window.
fn says(person: &Person, yes: bool) {
    person.yes.store(yes, SeqCst);
    person.away.store(false, SeqCst);
}

#[test]
fn both_show_the_same_and_a_phones_yes_is_done() {
    let (desk, here) = pc(60_000);
    // The window offers a yes for longer, and says so. The phone is told nothing of it.
    let mut c = reaches_phones(&desk);
    let steps = json!([{"do": "click", "target": "Import"}]);
    let call = json!({"name": "act", "arguments": {"app": "Form", "steps": steps}});
    let asked = Asked::of(&c.ask("tools/call", call));
    let q = &asked.question;
    assert_eq!((&q["computer"], &q["offers"]), (&json!("p".repeat(60)), &json!(["once"])));
    assert_eq!(q["heading"], "An agent wants to do this in Form:");
    let words: Vec<&str> = q["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
    assert_eq!(words[words.len() - 2], "The program that asks says it is for: tests");
    assert_eq!(words[words.len() - 1], "2 phones can answer on this PC.");
    until("it stands in the window", || here.open.load(SeqCst) == 1);
    let shown = here.shown.lock().unwrap()[0].clone();
    let only: Vec<&str> = shown.lines().filter(|l| !words.contains(l)).collect();
    assert_eq!(shown.lines().filter(|l| words.contains(l)).collect::<Vec<_>>(), words);
    assert!(only.len() == 1 && only[0].starts_with("“Allow until it closes”"), "{only:?}");
    let sent = asked.back(&mut c, steps, asked.yes());
    let (ok, text) = read(&c.answer(sent));
    assert!(ok && desk.record() == ["import"], "{text}");
    assert_eq!(here.open.load(SeqCst), 0);
}

#[test]
fn a_yes_in_the_window_is_done_once_the_client_has_heard() {
    let (desk, _) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    says(&desk.person, true);
    asked.is_told(&mut c, "window");
    assert!(desk.record().is_empty());
    let sent = asked.back(&mut c, risky(), heard(asked.question["id"].as_str().unwrap()));
    assert!(read(&c.answer(sent)).0 && desk.record() == ["import"]);
}

/// Whoever answered: what comes with the client's last request can make the rules stricter.
#[test]
fn a_never_that_came_meanwhile_holds() {
    for window in [true, false] {
        let (desk, _) = pc(60_000);
        let mut c = reaches_phones(&desk);
        let asked = asks(&mut c);
        let never = json!([{"id": "no", "answer": "never", "app": "*", "control": "Import…"}]);
        let layer = json!({"who": "machine", "name": "PC", "level": "full", "rules": never});
        c.caller = Some(json!({"name": "tests", "layers": [layer]}));
        let answer = if window {
            says(&desk.person, true);
            asked.is_told(&mut c, "window");
            heard(asked.question["id"].as_str().unwrap())
        } else {
            asked.yes()
        };
        let sent = asked.back(&mut c, risky(), answer);
        assert!(!read(&c.answer(sent)).0 && desk.record().is_empty(), "window: {window}");
    }
}

#[test]
fn without_a_phone_or_a_client_that_reaches_them_it_is_the_windows_alone() {
    let (desk, here) = pc(200);
    let (ok, text) = desk.client().act("Form", risky());
    assert!(!ok && here.shown.lock().unwrap().is_empty());
    has(&text, NOTHING);
    assert!(!text.contains("same answer"), "{text}");
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
    // The same with a client that does, and no phone.
    let (mut desk, here) = pc(200);
    let window = Pc { window: TheirWindow(Arc::clone(&desk.person)), here: Arc::clone(&here) };
    let engine = Engine::new(Arc::clone(&desk.fake) as _, Limits::default());
    let host = Host::new(engine, Box::new(window), Box::new(Friend), desk.note.clone());
    desk.host = Arc::new(host.waiting_at_most(Duration::from_millis(200), Duration::from_millis(200)));
    has(&reaches_phones(&desk).act("Form", risky()).1, NOTHING);
    assert!(here.shown.lock().unwrap().is_empty() && desk.person.asked.lock().unwrap().len() == 1);
}

#[test]
fn while_a_phone_has_one_every_other_is_refused_at_once() {
    let (desk, here) = pc(60_000);
    let (mut c, mut other, mut plain) = (reaches_phones(&desk), reaches_phones(&desk), desk.client());
    let asked = asks(&mut c);
    for c in [&mut other, &mut plain] {
        let (ok, text) = c.act("Other", risky());
        assert!(!ok, "{text}");
        has(&text, BUSY);
        assert!(!text.contains("same answer"), "{text}");
    }
    assert_eq!(here.shown.lock().unwrap().len(), 1);
    let sent = asked.back(&mut c, risky(), json!({"action": "decline"}));
    has(&read(&c.answer(sent)).1, "The person couldn't be asked, or said no");
    // It was no answer to them, so they can ask now.
    assert!(may_ask(&desk));
}

#[test]
fn a_question_for_the_window_alone_keeps_one_from_the_phones() {
    let (desk, _) = pc(60_000);
    let mut plain = desk.client();
    let first = plain.post_act("Form", risky());
    until("it is asked", || desk.person.asked.lock().unwrap().len() == 1);
    assert!(!may_ask(&desk));
    says(&desk.person, true);
    assert!(read(&plain.answer(first)).0);
    desk.person.away.store(true, SeqCst);
    until("the place is free", || may_ask(&desk));
}

/// From the question until its step is done, and not through the steps after it.
#[test]
fn the_place_is_held_until_the_step_is_done() {
    let (desk, _) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let steps = json!([risky()[0], {"do": "wait", "target": "never comes", "seconds": 5}]);
    let first = c.ask("tools/call", json!({"name": "act", "arguments": {"app": "Form", "steps": steps}}));
    let asked = Asked::of(&first);
    let pace = Arc::clone(&desk.person.pace);
    pace.slow.store(1_000, SeqCst);
    asked.back(&mut c, steps, asked.yes());
    asked.is_told(&mut c, "phone");
    until("the step has begun", || pace.begun.load(SeqCst) == 1);
    assert!(!may_ask(&desk) && desk.record().is_empty());
    until("the step is done", || desk.record() == ["import"]);
    until("the next step has begun", || may_ask(&desk));
    assert_eq!(c.any(Duration::ZERO), None, "the call goes on");
}

#[test]
fn the_same_question_gets_the_same_answer_for_a_while() {
    let (desk, here) = pc(1_500);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    let sent = asked.back(&mut c, risky(), json!({"action": "decline"}));
    let left = "This question gets the same answer for 1 more minutes: the person isn't asked it again.";
    for text in [read(&c.answer(sent)).1, c.act("Form", risky()).1] {
        has(&text, "The person couldn't be asked, or said no");
        has(&text, left);
    }
    assert_eq!(here.shown.lock().unwrap().len(), 1);
    // Another program's is its own, and so is the same one after that time.
    let mut other = reaches_phones(&desk);
    let theirs = asks(&mut other);
    let sent = theirs.back(&mut other, risky(), json!({"action": "cancel"}));
    has(&read(&other.answer(sent)).1, "The person couldn't be asked");
    asks(&mut other);
    other.die();
    pause(1_600);
    asks(&mut c);
}

#[test]
fn a_no_in_the_window_and_no_answer_hold_too() {
    let (desk, here) = pc(400);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    asked.is_told(&mut c, "time");
    has(&c.act("Form", risky()).1, NOTHING);
    assert_eq!(here.shown.lock().unwrap().len(), 1);
    let (desk, here) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    says(&desk.person, false);
    asked.is_told(&mut c, "window");
    has(&c.act("Form", risky()).1, NO);
    assert_eq!(here.shown.lock().unwrap().len(), 1);
}

#[test]
fn a_locked_computer_ends_it() {
    // Seen by itself.
    let (desk, here) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    here.locked.store(true, SeqCst);
    asked.is_told(&mut c, "locked");
    // Nobody is asked behind it, and it wasn't an answer.
    let (ok, text) = c.act("Form", risky());
    assert!(!ok && !text.contains("same answer") && here.shown.lock().unwrap().len() == 1);
    has(&text, LOCKED);
    here.locked.store(false, SeqCst);
    // A yes that is quicker than the next look: answered at the phone, and not done.
    let asked = asks(&mut c);
    here.locked.store(true, SeqCst);
    let sent = asked.back(&mut c, risky(), asked.yes());
    asked.is_told(&mut c, "phone");
    has(&read(&c.answer(sent)).1, LOCKED);
    assert!(desk.record().is_empty());
}

#[test]
fn a_stop_ends_it() {
    let (desk, here) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    desk.host.stop();
    asked.is_told(&mut c, "stopped");
    until("the window has closed", || here.open.load(SeqCst) == 0);
    assert!(desk.record().is_empty());
}

#[test]
fn quitting_ends_it_and_a_later_yes_does_nothing() {
    let (desk, here) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let asked = asks(&mut c);
    let (from, mut to, _end) = desk.connect(None);
    let began = Instant::now();
    assert_eq!(link::ask(Want::Quit, &mut BufReader::new(from), &mut to), Ok("ended".into()));
    asked.is_told(&mut c, "stopped");
    until("the window has closed", || here.open.load(SeqCst) == 0);
    assert!(began.elapsed() < Duration::from_secs(3), "{:?}", began.elapsed());
    let sent = asked.back(&mut c, risky(), asked.yes());
    assert!(!read(&c.answer(sent)).0 && desk.record().is_empty());
}

#[test]
fn sixteen_phones_are_the_most() {
    let (desk, _) = pc(60_000);
    assert!((3..=16).all(|n| desk.host.connect(key(n))));
    assert!(!desk.host.connect(key(17)));
    assert!(desk.host.connect(key(3)), "it is one of them");
}
