//! An agent's program that uses `app-store mcp`, and the person who answers in it.

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use app_store::mcp::Tools;
use app_store::programs::Programs;
use app_store::wire::{Request, Sent, Wire};
use asc::api::Fake;
use serde_json::{Value, json};

use crate::bench::{Desk, FAST, Ran, secret};
use crate::secrets::clean;

/// The practice copy, for a server that works on several threads.
#[derive(Clone)]
pub(crate) struct Shared {
    fake: Arc<Mutex<Fake>>,
    /// Hangs up for the agent's program, right before the request with this number arrives.
    hangs_up: Arc<Mutex<Option<(usize, PipeWriter)>>>,
}

impl Wire for Shared {
    fn send(&self, request: &Request) -> Sent {
        let mut end = self.hangs_up.lock().unwrap();
        if end.as_ref().is_some_and(|(at, _)| self.fake().log.borrow().len() == *at) {
            drop(end.take());
            // Until the tool has seen it.
            std::thread::sleep(Duration::from_millis(300));
        }
        self.fake().send(request)
    }
}

impl Shared {
    pub(crate) fn fake(&self) -> MutexGuard<'_, Fake> {
        self.fake.lock().unwrap()
    }
}

/// An agent's program, connected to the tool.
pub(crate) struct Client {
    pub(crate) apple: Shared,
    pub(crate) to: PipeWriter,
    pub(crate) from: BufReader<PipeReader>,
    pub(crate) asks: bool,
    /// It shows a whole plan on one card.
    pub(crate) plans: bool,
    /// What the last card had to unfold.
    pub(crate) texts: Value,
    pub(crate) keeps: Keeps,
}

/// Where the tool keeps what it replaces. Gone afterwards.
pub(crate) struct Keeps(pub(crate) PathBuf);

impl Drop for Keeps {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

/// How a use of the tool ended.
pub(crate) struct Told {
    /// What the person was asked.
    pub(crate) asked: Vec<String>,
    pub(crate) said: String,
    failed: bool,
}

impl Told {
    #[track_caller]
    pub(crate) fn ends(self, code: u8, says: &str) -> Told {
        assert!(self.said.contains(says), "no \"{says}\" in:\n{}", self.said);
        assert!(self.said.ends_with(&format!("Ends with {code}.")), "{}", self.said);
        // A look that finds something isn't a failure.
        assert!(self.failed == (code != 0) || !self.failed && self.asked.is_empty());
        // A code would be a yes that an agent can give itself.
        assert!(!self.said.contains("code    "), "{}", self.said);
        clean(&Ran { code, said: self.said.clone() });
        self
    }
}

impl Client {
    pub(crate) fn new(fake: Fake) -> Client {
        let apple = Shared { fake: Arc::new(Mutex::new(fake)), hangs_up: Arc::default() };
        let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let own = std::env::temp_dir().join(format!("app-store-kept-{}-{n}", std::process::id()));
        let keeps = Keeps(own.join("kept"));
        let (wire, folder) = (apple.clone(), keeps.0.clone());
        std::thread::spawn(move || {
            let secrets = ["ASC_KEY", "DEMO_NAME", "DEMO_PASSWORD"].map(|n| (n, secret(n).unwrap()));
            let secrets = json!(std::collections::BTreeMap::from(secrets)).to_string();
            let programs = Programs::only_from(folder.clone());
            Tools::new(&secrets, (Some(&wire), programs), FAST, &|| 1_000_000_000, Some(folder))
                .unwrap()
                .serve(BufReader::new(theirs), out);
        });
        Client { apple, to, from: BufReader::new(from), asks: true, plans: false, texts: Value::Null, keeps }
    }

    pub(crate) fn send(&mut self, id: u32, params: &Value) {
        let mut params = params.clone();
        let mut mark = if self.asks { json!({"dev.purepoint/person-only": {}}) } else { json!({}) };
        if self.plans {
            mark["dev.purepoint/person-only-plan"] = json!({});
        }
        params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {"elicitation": {}, "extensions": mark},
            "io.modelcontextprotocol/clientInfo": {"name": "tests"}});
        let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params});
        writeln!(self.to, "{line}").unwrap();
    }

    pub(crate) fn hear(&mut self) -> Value {
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].take()
    }

    /// Uses a command, says yes to everything, and is gone when this many requests have arrived since. Comes back once
    /// the tool is done.
    pub(crate) fn gone_after(self, requests: usize, call: &Value) -> Shared {
        let mut client = self;
        client.send(1, call);
        let mut result = client.hear();
        loop {
            let text = result["inputRequests"]["allow"]["params"]["message"].as_str().unwrap().to_owned();
            let mut again = call.clone();
            again["requestState"] = result["requestState"].clone();
            again["inputResponses"] = json!({"allow": yes(&text)});
            // The last part, or the only one.
            let part = text
                .split_once(" (")
                .and_then(|_| text.split('(').find_map(|p| p.split_once(')')?.0.split_once(" of ")));
            if part.is_none_or(|(n, all)| n == all) {
                client.apple.fake().log.borrow_mut().clear();
                let own = client.to.try_clone().unwrap();
                *client.apple.hangs_up.lock().unwrap() = Some((requests, own));
                client.send(1, &again);
                break;
            }
            client.send(1, &again);
            result = client.hear();
        }
        let Client { apple, to, mut from, .. } = client;
        drop(to);
        assert_eq!(from.read_line(&mut String::new()).unwrap(), 0);
        apple
    }

    /// Uses a command, and answers each question with what `person` says to it.
    pub(crate) fn run(&mut self, desk: &Desk, command: &str, person: &mut dyn FnMut(&str) -> Value) -> Told {
        let tool = if ["check", "compare", "status"].contains(&command) { "look" } else { "run" };
        let call =
            json!({"name": tool, "arguments": {"command": command, "brief": desk.dir.join("brief.toml")}});
        self.call(&call, person)
    }

    /// Gives the tool the text of the App Privacy page.
    pub(crate) fn declared(&mut self, desk: &Desk, page: &str) -> Told {
        let given = json!({"command": "declared", "brief": desk.dir.join("brief.toml"), "page": page});
        self.call(&json!({"name": "look", "arguments": given}), &mut nobody)
    }

    pub(crate) fn call(&mut self, call: &Value, person: &mut dyn FnMut(&str) -> Value) -> Told {
        self.send(1, call);
        let mut asked = Vec::new();
        loop {
            let result = self.hear();
            if result["resultType"] == "complete" {
                let said = result["content"][0]["text"].as_str().unwrap().to_owned();
                // Such as a program without a stand-in.
                assert!(!said.contains("Something went wrong in here"), "it broke: {said}");
                return Told { asked, said, failed: result["isError"] == true };
            }
            let question = &result["inputRequests"]["allow"]["params"];
            // Nothing sent to Apple can be allowed for a job or for good.
            assert_eq!(question["requestedSchema"]["properties"]["allow"]["enum"], json!(["once"]));
            let mut text = question["message"].as_str().unwrap().to_owned();
            let mark = &question["_meta"]["dev.purepoint/person-only"];
            let plan = &mark["plan"];
            assert!(self.plans || plan.is_null());
            self.texts = mark["texts"].clone();
            assert!(!plan.is_null() || self.texts.is_null());
            for line in plan.as_array().into_iter().flatten() {
                text += &format!("\n{}", line.as_str().unwrap());
            }
            let mut again = call.clone();
            again["requestState"] = result["requestState"].clone();
            again["inputResponses"] = json!({"allow": person(&text)});
            asked.push(text);
            self.send(1, &again);
        }
    }
}

pub(crate) fn answer(action: &str, content: &Value, meta: &Value) -> Value {
    json!({"action": action, "content": content, "_meta": meta})
}

pub(crate) fn yes(_: &str) -> Value {
    answer("accept", &json!({"allow": "once"}), &json!({"dev.purepoint/answered-by": "person"}))
}

/// Says yes to the first question, with all its parts, and no when they are asked again with a new plan.
pub(crate) fn once() -> impl FnMut(&str) -> Value {
    let mut asked = 0;
    move |q| {
        let part = q.split('(').find_map(|p| p.split_once(')')?.0.split_once(" of "));
        asked += u32::from(part.is_none_or(|(n, _)| n == "1"));
        if asked == 1 {
            yes(q)
        } else {
            answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}))
        }
    }
}

pub(crate) fn nobody(question: &str) -> Value {
    panic!("asked: {question}")
}
