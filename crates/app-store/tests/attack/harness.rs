//! A client that can misbehave, and an Apple at which something can happen before any request.

use std::fs;
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Seek, SeekFrom, Write, pipe};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Barrier, Mutex, MutexGuard, Once, OnceLock};

use app_store::brief::Brief;
use app_store::mcp::Tools;
use app_store::programs::Programs;
use app_store::project::{Place, wanted};
use app_store::wire::{Body, Request, Sent, Wire};
use asc::api::store::{OURS, Thing};
use asc::api::{Fake, key};
use serde_json::{Value, json};

use crate::bench::{Desk, FAST, PASSWORD, secret};

type Before = Box<dyn FnMut(&Request, &Fake) + Send>;

/// The practice copy, with what happens right before a request, and with the bytes of every file that was sent.
#[derive(Clone)]
pub struct Apple {
    fake: Arc<Mutex<Fake>>,
    before: Arc<Mutex<Option<Before>>>,
    pub files: Arc<Mutex<Vec<u8>>>,
    /// Where the first write of each copy of the tool waits for the other's, if it is to.
    pub writes_meet: Arc<OnceLock<Barrier>>,
    /// Whether this copy has met it.
    met: Arc<Once>,
}

impl Apple {
    pub fn fake(&self) -> MutexGuard<'_, Fake> {
        self.fake.lock().unwrap()
    }

    pub fn before(&self, then: impl FnMut(&Request, &Fake) + Send + 'static) {
        *self.before.lock().unwrap() = Some(Box::new(then));
    }

    pub fn sent(&self) -> String {
        String::from_utf8_lossy(&self.files.lock().unwrap()).into_owned()
    }

    pub fn writes(&self) -> Vec<String> {
        self.fake().writes()
    }
}

impl Wire for Apple {
    fn send(&self, request: &Request) -> Sent {
        // Before the practice copy is taken, or the other couldn't get as far.
        if let Some(meet) = self.writes_meet.get().filter(|_| request.method != "GET") {
            self.met.call_once(|| {
                meet.wait();
            });
        }
        let fake = self.fake();
        if let Some(then) = self.before.lock().unwrap().as_mut() {
            then(request, &fake);
        }
        // Read when it is sent, as the real one does.
        if let Body::Part { file, offset, length } = &request.body {
            let mut from: &fs::File = file;
            from.seek(SeekFrom::Start(*offset)).unwrap();
            from.take(*length).read_to_end(&mut self.files.lock().unwrap()).unwrap();
        }
        // In Apple's own API file (4.6.1) `filter[version]` of /v1/builds is a list, `style: form, explode: false`:
        // values with commas between. The practice copy knows only one value there.
        let mark = "filter%5Bversion%5D=";
        if request.url.contains("/v1/builds?")
            && let Some((head, rest)) = request.url.split_once(mark)
            && let Some((list, tail)) = rest.split_once('&')
            && list.contains(',')
        {
            let mut last = Sent::NotSent("no value".to_owned());
            for one in list.split(',') {
                let url = format!("{head}{mark}{one}&{tail}");
                last = fake.send(&Request { url, ..request.clone() });
                if matches!(&last, Sent::Answered(a) if a.body.contains("\"id\"")) {
                    break;
                }
            }
            return last;
        }
        fake.send(request)
    }
}

pub struct Client {
    pub apple: Apple,
    pub to: PipeWriter,
    pub from: BufReader<PipeReader>,
    /// Where the tool keeps what it replaces.
    pub keeps: PathBuf,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.keeps.parent().unwrap());
    }
}

pub struct Told {
    pub asked: Vec<String>,
    pub said: String,
}

impl Told {
    #[track_caller]
    pub fn ends(self, code: u8, says: &str) -> Told {
        assert!(self.said.ends_with(&format!("Ends with {code}.")), "{:?}\n{}", self.asked, self.said);
        assert!(self.said.contains(says), "no \"{says}\" in {}", self.said);
        self
    }
}

pub fn call(desk: &Desk, command: &str) -> Value {
    call_at(&desk.dir.join("brief.toml"), command)
}

pub fn call_at(brief: &Path, command: &str) -> Value {
    let tool = if ["check", "compare", "status"].contains(&command) { "look" } else { "run" };
    json!({"name": tool, "arguments": {"command": command, "brief": brief}})
}

pub fn line(id: u32, params: &Value) -> Value {
    let mut params = params.clone();
    params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {"elicitation": {},
            "extensions": {"dev.purepoint/person-only": {}}},
        "io.modelcontextprotocol/clientInfo": {"name": "tests"}});
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params})
}

/// The same call, with an answer to the question in `asked`.
pub fn back(call: &Value, asked: &Value, answer: &Value) -> Value {
    let mut again = call.clone();
    again["requestState"] = asked["requestState"].clone();
    again["inputResponses"] = json!({"allow": answer});
    again
}

impl Client {
    pub fn new(fake: Fake) -> Client {
        Client::with(fake, &[])
    }

    /// With more secrets than the three of the brief.
    pub fn with(fake: Fake, more: &[(&str, &str)]) -> Client {
        let (fake, before, files) = (Arc::new(Mutex::new(fake)), Arc::default(), Arc::default());
        let apple = Apple { fake, before, files, writes_meet: Arc::default(), met: Arc::new(Once::new()) };
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let own = std::env::temp_dir().join(format!("app-store-attack-{}-{n}", std::process::id()));
        Client::at(apple, more, own.join("kept"))
    }

    /// Another copy of the tool, for the same account and with the same folder.
    pub fn beside(&self) -> Client {
        Client::at(self.apple.clone(), &[], self.keeps.clone())
    }

    fn at(apple: Apple, more: &[(&str, &str)], keeps: PathBuf) -> Client {
        let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        let wire = Apple { met: Arc::new(Once::new()), ..apple.clone() };
        let mut secrets = json!({});
        for name in ["ASC_KEY", "DEMO_NAME", "DEMO_PASSWORD"] {
            secrets[name] = json!(secret(name).unwrap());
        }
        more.iter().for_each(|(name, value)| secrets[*name] = json!(value));
        let folder = keeps.clone();
        std::thread::spawn(move || {
            let tools = Tools::new(
                &secrets.to_string(),
                (Some(&wire), Programs::only_from(folder.clone())),
                FAST,
                &|| 1_000_000_000,
                Some(folder),
            )
            .unwrap();
            tools.serve(BufReader::new(theirs), out);
        });
        Client { apple, to, from: BufReader::new(from), keeps }
    }

    /// All that it kept, as text.
    pub fn kept(&self) -> String {
        kept(&self.keeps)
    }

    pub fn say(&mut self, line: &Value) {
        writeln!(self.to, "{line}").unwrap();
    }

    pub fn hear(&mut self) -> Value {
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    pub fn run(&mut self, desk: &Desk, command: &str, person: &mut dyn FnMut(&str) -> Value) -> Told {
        self.run_at(&desk.dir.join("brief.toml"), command, person)
    }

    pub fn run_at(&mut self, brief: &Path, command: &str, person: &mut dyn FnMut(&str) -> Value) -> Told {
        let call = call_at(brief, command);
        self.say(&line(1, &call));
        let mut asked = Vec::new();
        loop {
            let result = self.hear()["result"].take();
            if result["resultType"] == "complete" {
                let said = result["content"][0]["text"].as_str().unwrap().to_owned();
                // Such as a program without a stand-in.
                assert!(!said.contains("Something went wrong in here"), "it broke: {said}");
                return Told { asked, said };
            }
            let text = message(&result);
            let answer = person(&text);
            asked.push(text);
            self.say(&line(1, &back(&call, &result, &answer)));
        }
    }
}

/// All that was kept in this folder, as text.
pub fn kept(keeps: &Path) -> String {
    crate::bench::kept(keeps).iter().map(|l| format!("{l}\n")).collect()
}

pub fn message(result: &Value) -> String {
    result["inputRequests"]["allow"]["params"]["message"].as_str().unwrap().to_owned()
}

pub fn yes(_: &str) -> Value {
    json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": "person"}})
}

/// Says yes to the first question, with all its parts, and no when they are asked again with a new plan.
pub fn once() -> impl FnMut(&str) -> Value {
    let mut asked = 0;
    move |q| {
        let part = q.split('(').find_map(|p| p.split_once(')')?.0.split_once(" of "));
        asked += u32::from(part.is_none_or(|(n, _)| n == "1"));
        if asked == 1 { yes(q) } else { no(q) }
    }
}

pub fn no(_: &str) -> Value {
    json!({"action": "decline", "_meta": {"dev.purepoint/answered-by": "person"}})
}

/// Changes an attribute of all our things of a kind.
pub fn set(fake: &Fake, kind: &str, name: &str, value: &Value) {
    let mut store = fake.store.borrow_mut();
    for t in store.things.iter_mut().filter(|t| t.kind == kind && t.app == OURS) {
        t.attributes.insert(name.to_owned(), value.clone());
    }
}

/// The version of the brief.
pub fn version(fake: &Fake) -> Thing {
    let store = fake.store.borrow();
    store.all("appStoreVersions").find(|t| t.app == OURS && t.text("versionString") == "1.1").unwrap().clone()
}

/// An attribute of the version of the brief.
pub fn set_version(fake: &Fake, name: &str, value: Value) {
    let id = version(fake).id;
    let mut store = fake.store.borrow_mut();
    store.find("appStoreVersions", &id).unwrap().attributes.insert(name.to_owned(), value);
}

/// Changes the version's first description, as a person on the website does.
pub fn describe(fake: &Fake, text: &str) {
    let version = version(fake).id;
    let mut store = fake.store.borrow_mut();
    let words = store.under(&version, "appStoreVersionLocalizations")[0].id.clone();
    let words = store.find("appStoreVersionLocalizations", &words).unwrap();
    words.attributes.insert("description".to_owned(), json!(text));
}

pub fn description(fake: &Fake) -> String {
    let version = version(fake).id;
    fake.store.borrow().under(&version, "appStoreVersionLocalizations")[0].text("description").to_owned()
}

/// An account with all of the brief filled in.
pub fn filled(desk: &Desk) -> Fake {
    let fake = crate::bench::apple();
    desk.run("fill", &fake).ends(0, "");
    fake.log.borrow_mut().clear();
    fake
}

/// Nothing in it that is asked about.
pub fn quiet() -> Desk {
    Desk::new()
        .with("leave = []", "leave = [\"encryption\", \"testflight\"]")
        .with("[encryption]\nuses_non_exempt = false\n", "")
        .with("[testflight]\ngroups = [\"Friends\"]\n", "")
}

/// Puts a package where `build` puts it.
pub fn package(desk: &Desk, content: &str) -> std::path::PathBuf {
    let brief = Brief::read(&fs::read_to_string(desk.dir.join("brief.toml")).unwrap()).unwrap();
    let place = Place::of(&wanted(&brief), &desk.dir);
    fs::create_dir_all(place.export()).unwrap();
    let file = place.export().join("Notes.ipa");
    fs::write(&file, content).unwrap();
    place.keep(&wanted(&brief)).unwrap();
    file
}

/// A program in the desk's folder, which comes first where the tool looks for programs.
pub fn plant(desk: &Desk, name: &str, script: &str) {
    let file = desk.dir.join(name);
    fs::write(&file, format!("#!/bin/sh\nd=$(dirname \"$0\")\n{script}")).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Uses a tool of the real program, which gets its secrets over a real pipe. Its first answer and all it wrote, or
/// nothing once it asks for a way to Apple: the way out of here is this test, which gives it none.
pub fn program(desk: &Desk, command: &str) -> Option<(Value, String)> {
    let secrets = json!({"ASC_KEY": key(), "DEMO_NAME": "reviewer-1", "DEMO_PASSWORD": PASSWORD});
    let file = desk.dir.join("secrets");
    fs::write(&file, secrets.to_string()).unwrap();
    let way = TcpListener::bind("127.0.0.1:0").unwrap();
    way.set_nonblocking(true).unwrap();
    let mut run = crate::made_up::command("/bin/sh", &desk.dir);
    let bin = env!("CARGO_BIN_EXE_app-store");
    run.args(["-c", "exec 4<&0; cat \"$1\" | exec \"$2\" mcp 3<&0 0<&4 4<&-", "sh"]).arg(&file).arg(bin);
    run.env("PATH", format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", desk.dir.display()));
    crate::made_up::through(&mut run, way.local_addr().unwrap().port());
    let mut run = run.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut to = run.stdin.take().unwrap();
    writeln!(to, "{}", line(1, &call(desk, command))).unwrap();
    let (tell, heard) = std::sync::mpsc::channel();
    let mut from = BufReader::new(run.stdout.take().unwrap());
    std::thread::spawn(move || {
        let mut said = String::new();
        let _ = from.read_line(&mut said);
        let _ = tell.send(said);
    });
    for _ in 0..400 {
        if way.accept().is_ok() {
            run.kill().unwrap();
            run.wait().unwrap();
            return None;
        }
        if let Ok(said) = heard.recv_timeout(std::time::Duration::from_millis(25)) {
            drop(to);
            let out = run.wait_with_output().unwrap();
            let result = serde_json::from_str::<Value>(&said).unwrap()["result"].take();
            return Some((result, said + &String::from_utf8_lossy(&out.stderr)));
        }
    }
    run.kill().unwrap();
    run.wait().unwrap();
    panic!("nothing within ten seconds");
}
