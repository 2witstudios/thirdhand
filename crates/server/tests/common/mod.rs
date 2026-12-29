//! A host on a desktop that isn't real, but whose waits take as long as they say, and clients for it.
#![allow(dead_code, unreachable_pub, clippy::unwrap_used, clippy::panic)]

pub mod asking;
pub mod mute;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, PipeWriter, Write, pipe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use engine::guard::{Question, Said};
use engine::rules::{Caller, Level};
use engine::{Engine, Limits};
use hands::fake::{Fake, FakeApp};
use hands::*;
use serde_json::{Value, json};
use server::{Host, Known, Peer, Served, Who, Window};

/// The fake desktop, waiting for real, whose apps can take a while to do anything.
pub struct Paced(pub Arc<Fake>, pub Arc<Pace>);

#[derive(Default)]
pub struct Pace {
    /// How many milliseconds an app takes for a step.
    pub slow: AtomicU64,
    /// How many steps have begun.
    pub begun: AtomicUsize,
}

impl Hands for Paced {
    fn now(&self) -> Moment {
        self.0.now()
    }
    fn uptime(&self) -> Option<Duration> {
        self.0.uptime()
    }
    fn shut(&self) -> Option<&'static str> {
        self.0.shut()
    }
    fn apps(&self) -> Vec<App> {
        self.0.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        assert!(name != "panic", "as asked");
        self.0.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.0.read(app, scope, until)
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.0.menu(app, which, until)
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        self.1.begun.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(self.1.slow.load(Ordering::SeqCst)));
        self.0.act(permit, until)
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        std::thread::sleep(until.since(self.0.now()));
        self.0.events(app, until)
    }
    fn person(&self) -> hands::Person {
        self.0.person()
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.0.awaits(app, page);
    }
    fn give_back(&self) {
        self.0.give_back();
    }
}

/// The person at the platform's own window.
#[derive(Default)]
pub struct Person {
    pub yes: AtomicBool,
    /// Says it for the whole job.
    pub job: AtomicBool,
    pub asked: Mutex<Vec<Question>>,
    /// Never answers: the question stays until it is over.
    pub away: AtomicBool,
    /// Has the focus in the window.
    pub reached: AtomicBool,
    /// Comes to it only once it is over.
    pub late: AtomicBool,
    /// What it was asked about thirdhand itself.
    pub confirms: Mutex<Vec<String>>,
    /// Hasn't let it use the apps yet.
    pub forbids: AtomicBool,
    /// That goes for the app "Form" only.
    pub only: AtomicBool,
    /// Each time it was asked for that: for which app, and at which level.
    pub lacked: Mutex<Vec<(String, Level)>>,
    /// They are never shown a question.
    pub unseen: AtomicBool,
    /// Their stop key doesn't work.
    pub lost: AtomicBool,
    /// Each time that was asked for: whether an agent was at work.
    pub at_work: Mutex<Vec<bool>>,
    /// A version from before is there.
    pub kept: AtomicBool,
    pub pace: Arc<Pace>,
}

impl Person {
    fn waits(&self, over: &dyn Fn() -> bool) {
        while self.away.load(Ordering::SeqCst) {
            if over() {
                self.reached.fetch_or(self.late.load(Ordering::SeqCst), Ordering::SeqCst);
                // It asks again as it closes.
                over();
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

pub struct TheirWindow(pub Arc<Person>);

impl Window for TheirWindow {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        self.0.asked.lock().unwrap().push(question.clone());
        self.0.waits(over);
        if self.0.unseen.load(Ordering::SeqCst) {
            return Said::Unanswered("It was never shown");
        }
        match (self.0.yes.load(Ordering::SeqCst), self.0.job.load(Ordering::SeqCst)) {
            (true, true) => Said::Job,
            (true, false) => Said::Once,
            _ => Said::No,
        }
    }
    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool {
        assert!(words.ends_with("Allow only if it was you who asked for this just now."));
        self.0.confirms.lock().unwrap().push(heading.to_owned());
        self.0.waits(over);
        self.0.yes.load(Ordering::SeqCst)
    }
    fn before(&self) -> Option<String> {
        self.0.kept.load(Ordering::SeqCst).then(|| "0.0.9".to_owned())
    }
    fn reached(&self) -> bool {
        self.0.reached.load(Ordering::SeqCst)
    }
    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        let open = self.0.only.load(Ordering::SeqCst) && app.name != "Form";
        if open || !self.0.forbids.load(Ordering::SeqCst) {
            return Ok(false);
        }
        self.0.lacked.lock().unwrap().push((app.name.clone(), level));
        self.0.waits(over);
        if self.0.forbids.load(Ordering::SeqCst) {
            return Err("The person has to allow it.".into());
        }
        Ok(true)
    }
    fn stop_key(&self, at_work: bool) -> Option<&'static str> {
        self.0.at_work.lock().unwrap().push(at_work);
        self.0.lost.load(Ordering::SeqCst).then_some("The key is lost.")
    }
    fn allowed(&self) -> Option<String> {
        self.0.forbids.load(Ordering::SeqCst).then(|| "It may use no app.".to_owned())
    }
}

/// Knows one program that really asks the person.
pub struct Friend;

/// An agent at Ask that may use every app. What is asked about an app by itself isn't what these tests are about.
pub fn caller(name: &str) -> Caller {
    let every = json!({"id": "apps", "app": "*", "answer": "allow"});
    let machine = json!({"who": "machine", "name": "tests", "level": "ask", "rules": [every]});
    Caller::read(&json!({"name": name, "layers": [machine]})).unwrap()
}

impl Who for Friend {
    fn is(&self, peer: &Peer, says: &str) -> Known {
        let caller = caller(says);
        Known { caller, speaks_for_person: peer.process == Some(FRIEND) }
    }
}
pub const FRIEND: u32 = 7;

pub struct Desk {
    pub fake: Arc<Fake>,
    pub person: Arc<Person>,
    pub host: Arc<Host>,
    pub note: PathBuf,
}

impl Desk {
    pub fn new(apps: Vec<FakeApp>) -> Desk {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let note = std::env::temp_dir().join(format!("thirdhand-{}-{n}", std::process::id())).join("stopped");
        let fake = Arc::new(Fake::new(apps));
        fake.world().front = Some(99);
        let person = Arc::new(Person::default());
        let host = Arc::new(Desk::host(&fake, &person, &note));
        Desk { fake, person, host, note }
    }

    pub fn host(fake: &Arc<Fake>, person: &Arc<Person>, note: &std::path::Path) -> Host {
        Desk::host_with(fake, person, note, Box::new(Friend))
    }

    pub fn host_with(
        fake: &Arc<Fake>,
        person: &Arc<Person>,
        note: &std::path::Path,
        who: Box<dyn Who>,
    ) -> Host {
        let engine =
            Engine::new(Arc::new(Paced(Arc::clone(fake), Arc::clone(&person.pace))), Limits::default());
        Host::new(engine, Box::new(TheirWindow(Arc::clone(person))), who, note.to_owned())
    }

    /// The bytes to and from the host, as a pipe or socket would carry them.
    pub fn connect(&self, process: Option<u32>) -> (std::io::PipeReader, PipeWriter, Receiver<Served>) {
        let ((from_us, to_host), (from_host, to_us)) = (pipe().unwrap(), pipe().unwrap());
        let (host, (ended, end)) = (Arc::clone(&self.host), channel());
        std::thread::spawn(move || ended.send(host.serve(from_us, to_us, Peer { process, token: None })));
        (from_host, to_host, end)
    }

    pub fn client(&self) -> Client {
        Client::new(self.connect(None))
    }

    /// One whose user is the person, says whoever knows.
    pub fn friend(&self) -> Client {
        let mut client = Client::new(self.connect(Some(FRIEND)));
        client.can =
            json!({"elicitation": {"form": {}, "url": {}}, "extensions": {"dev.purepoint/person-only": {}}});
        // It says which rules hold with every call. This computer's own say the rest.
        let every = json!({"id": "every", "app": "*", "answer": "allow"});
        let layer = json!({"who": "machine", "name": "tests", "level": "ask", "rules": [every]});
        client.caller = Some(json!({"name": "tests", "layers": [layer]}));
        client
    }

    pub fn record(&self) -> Vec<String> {
        self.fake.world().apps[0].record.clone()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.note);
        let _ = self.note.parent().map(std::fs::remove_dir);
    }
}

pub struct Client {
    pub to: Option<PipeWriter>,
    from: Receiver<Value>,
    pub end: Receiver<Served>,
    early: HashMap<String, Value>,
    pub can: Value,
    /// What it says of the agent with every call, if anything.
    pub caller: Option<Value>,
    next: u64,
}

impl Client {
    pub fn new((from, mut to, end): (std::io::PipeReader, PipeWriter, Receiver<Served>)) -> Client {
        to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
        let (tell, heard) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines() {
                let Ok(line) = line else { return };
                let _ = tell.send(serde_json::from_str(&line).unwrap());
            }
        });
        assert_eq!(heard.recv_timeout(LONG).unwrap(), json!({"ok": true, "text": ""}));
        Client {
            to: Some(to),
            from: heard,
            end,
            early: HashMap::new(),
            can: json!({}),
            caller: None,
            next: 1,
        }
    }

    pub fn raw(&mut self, line: &str) {
        let to = self.to.as_mut().unwrap();
        to.write_all(line.as_bytes()).and_then(|()| to.write_all(b"\n")).unwrap();
    }

    /// Sends a request of the modern protocol, and gives its number.
    pub fn post(&mut self, method: &str, params: Value) -> u64 {
        let (id, line) = self.message(method, params);
        self.raw(&line);
        id
    }

    /// The same, without sending it.
    pub fn message(&mut self, method: &str, mut params: Value) -> (u64, String) {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "tests", "version": "0"},
            "io.modelcontextprotocol/clientCapabilities": self.can,
        });
        if let Some(caller) = &self.caller {
            params["_meta"]["dev.purepoint/caller"] = caller.clone();
        }
        self.line(method, params)
    }

    fn line(&mut self, method: &str, params: Value) -> (u64, String) {
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        (self.next, line.to_string())
    }

    pub fn plain(&mut self, method: &str, params: Value) -> u64 {
        let (id, line) = self.line(method, params);
        self.raw(&line);
        id
    }

    pub fn any(&mut self, most: Duration) -> Option<Value> {
        self.from.recv_timeout(most).ok()
    }

    /// The answer to a request, whichever others come first.
    pub fn answer(&mut self, id: u64) -> Value {
        let (key, end) = (id.to_string(), Instant::now() + LONG);
        loop {
            if let Some(answer) = self.early.remove(&key) {
                return answer;
            }
            let left = end.saturating_duration_since(Instant::now());
            let m = self.from.recv_timeout(left).unwrap_or_else(|_| panic!("no answer to {id}"));
            self.early.insert(m["id"].to_string(), m);
        }
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.post(method, params);
        self.answer(id)
    }

    pub fn post_act(&mut self, app: &str, steps: Value) -> u64 {
        self.post("tools/call", json!({"name": "act", "arguments": {"app": app, "steps": steps}}))
    }

    pub fn act(&mut self, app: &str, steps: Value) -> (bool, String) {
        let id = self.post_act(app, steps);
        read(&self.answer(id))
    }

    pub fn look(&mut self, app: &str) -> (bool, String) {
        read(&self.ask("tools/call", json!({"name": "look", "arguments": {"app": app}})))
    }

    /// As when its process is killed.
    pub fn die(&mut self) {
        self.to = None;
    }
}

pub const LONG: Duration = Duration::from_secs(10);

/// Whether a tool worked, and what it said.
#[track_caller]
pub fn read(answer: &Value) -> (bool, String) {
    let result = &answer["result"];
    let text = result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no text in {answer}"));
    (result["isError"] == false, text.to_owned())
}

#[track_caller]
pub fn has(text: &str, what: &str) {
    assert!(text.contains(what), "no {what:?} in:\n{text}");
}
