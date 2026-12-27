//! One client: its requests in, the answers out, several at once.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::Scope;

use engine::Call;
use engine::guard::Ask;
use serde_json::{Value, json};

use crate::host::{Host, Peer, Tool};
use crate::link;
use crate::question::{Reply, Talk, Through, Waiting};
use crate::rpc::{
    self, About, INVALID_PARAMS, INVALID_REQUEST, Kind, Message, NO_SUCH_METHOD, Request, Wrong,
};
use crate::tools;

/// More at once than any agent has use for.
const MOST: usize = 32;

/// A connected client.
pub(crate) struct Connection<'h> {
    host: &'h Host,
    peer: Peer,
    out: Mutex<Box<dyn Write + Send>>,
    /// Tools in use, by the request that waits for the answer.
    calls: Mutex<HashMap<String, Arc<Talk>>>,
    /// Those that may be waiting for the client's user, by their token.
    talks: Mutex<HashMap<String, Arc<Talk>>>,
    /// What an older client said when it began.
    began: Mutex<Option<About>>,
    tokens: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<'h> Connection<'h> {
    pub(crate) fn new(host: &'h Host, out: Box<dyn Write + Send>, peer: Peer) -> Connection<'h> {
        Connection {
            host,
            peer,
            out: Mutex::new(out),
            calls: Mutex::default(),
            talks: Mutex::default(),
            began: Mutex::default(),
            tokens: AtomicU64::new(1),
        }
    }

    /// Serves until the client is gone, and what it asked for has ended.
    pub(crate) fn serve(&self, mut from: impl BufRead) {
        std::thread::scope(|scope| {
            while let Some(line) = link::line(&mut from) {
                if line.trim_ascii().is_empty() {
                    continue;
                }
                match serde_json::from_slice(&line) {
                    // The protocol of March 2025 had several in one line.
                    Ok(Value::Array(all)) if !all.is_empty() => all.iter().for_each(|m| self.take(scope, m)),
                    Ok(m) => self.take(scope, &m),
                    Err(_) => self.send(&rpc::error(&Value::Null, -32700, "Not JSON", None)),
                }
            }
            // Whoever asked is gone: nothing more is done for them.
            for talk in lock(&self.talks).values() {
                talk.end();
            }
        });
    }

    fn send(&self, message: &Value) {
        // If nobody is there any more, reading ends as well.
        let _ = link::say(&mut *lock(&self.out), message);
    }

    fn refuse(&self, id: &Value, code: i32, why: &str) {
        self.send(&rpc::error(id, code, why, None));
    }

    pub(crate) fn reply(&self, reply: Reply) {
        let (waiting, kind, result) = match reply {
            Reply::Ask { waiting, result } => (waiting, Kind::InputRequired, result),
            Reply::Done { waiting, text, failed } => {
                let content = json!([{"type": "text", "text": text}]);
                (waiting, Kind::Complete, json!({"content": content, "isError": failed}))
            }
        };
        lock(&self.calls).remove(&waiting.id.to_string());
        self.send(&rpc::result(&waiting.id, waiting.modern, kind, result));
    }

    fn take<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>, message: &Value) {
        match rpc::read(message) {
            Ok(Message::Request(request)) => self.answer(scope, request),
            Ok(Message::Cancelled(id)) => {
                let talk = lock(&self.calls).remove(&id.to_string());
                if let Some(talk) = talk {
                    talk.end();
                }
            }
            Ok(Message::Other) => {}
            Err(Wrong(answer)) => self.send(&answer),
        }
    }

    fn answer<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>, request: Request) {
        let Request { id, method, params, about } = request;
        let modern = about.is_some();
        let done = |kind, result| self.send(&rpc::result(&id, modern, kind, result));
        let about = about.or_else(|| lock(&self.began).clone());
        match (method.as_str(), about) {
            ("initialize", _) => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = rpc::LEGACY.iter().find(|v| **v == asked).unwrap_or(&rpc::LEGACY[0]);
                // They can be asked only the old way, which isn't spoken here: the window asks instead.
                let about = About { client: rpc::name(&params["clientInfo"]), asks: false };
                *lock(&self.began) = Some(about);
                let result = json!({"protocolVersion": version, "capabilities": {"tools": {}},
                    "serverInfo": rpc::server(), "instructions": tools::INSTRUCTIONS});
                self.send(&rpc::result(&id, false, Kind::Complete, result));
            }
            ("ping", _) => done(Kind::Complete, json!({})),
            (_, None) => {
                self.refuse(
                    &id,
                    INVALID_PARAMS,
                    "Say the protocol version in `_meta`, or begin with `initialize`",
                );
            }
            ("server/discover", _) => {
                let result = json!({"supportedVersions": rpc::versions(), "capabilities": {"tools": {}},
                    "instructions": tools::INSTRUCTIONS});
                done(Kind::Lasting, result);
            }
            ("tools/list", _) => done(Kind::Lasting, json!({"tools": tools::list()})),
            ("tools/call", Some(about)) => self.call(scope, Waiting { id, modern }, &params, &about),
            _ => self.refuse(&id, NO_SUCH_METHOD, "Method not found"),
        }
    }

    /// Uses a tool, or goes on with one that was waiting for the client's user.
    fn call<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>, waiting: Waiting, params: &Value, about: &About) {
        let tool = match Tool::read(params["name"].as_str().unwrap_or_default(), &params["arguments"]) {
            None => return self.refuse(&waiting.id, INVALID_PARAMS, "Unknown tool"),
            Some(Err(text)) => return self.reply(Reply::Done { waiting, text, failed: true }),
            Some(Ok(tool)) => tool,
        };
        let key = waiting.id.to_string();
        if lock(&self.calls).contains_key(&key) {
            return self.refuse(&waiting.id, INVALID_REQUEST, "That `id` is in use");
        }
        if let Some(token) = params.get("requestState") {
            let known = lock(&self.talks).get(token.as_str().unwrap_or_default()).cloned();
            // Only the request that was asked about can be gone on with, and only once.
            let Some(talk) = known.filter(|t| t.tool == tool && t.open()) else {
                return self.refuse(
                    &waiting.id,
                    INVALID_PARAMS,
                    "Nothing is waiting under that `requestState`",
                );
            };
            lock(&self.calls).insert(key, Arc::clone(&talk));
            if let Some(reply) = talk.resume(waiting, &params["inputResponses"]) {
                let over = matches!(reply, Reply::Done { .. });
                self.reply(reply);
                if over {
                    lock(&self.talks).remove(&talk.token);
                }
            }
            return;
        }
        let mut talks = lock(&self.talks);
        if talks.len() >= MOST {
            // Answers nobody came back for make room first.
            talks.retain(|_, t| !t.kept());
        }
        let full = talks.len() >= MOST;
        drop(talks);
        if full {
            let text = "Too many calls at once. Wait for one to finish.".to_owned();
            return self.reply(Reply::Done { waiting, text, failed: true });
        }
        let known = self.host.who.is(&self.peer, &about.client);
        let token = self.tokens.fetch_add(1, Ordering::Relaxed).to_string();
        let talk = Arc::new(Talk::new(token.clone(), tool, waiting));
        lock(&self.calls).insert(key, Arc::clone(&talk));
        lock(&self.talks).insert(token, Arc::clone(&talk));
        let through = about.asks && known.speaks_for_person;
        scope.spawn(move || {
            let (own, theirs) = (
                self.host.window(),
                Through { connection: self, talk: Arc::clone(&talk), patience: self.host.patience },
            );
            let person: &dyn Ask = if through { &theirs } else { &own };
            let call = Call { caller: known.caller, person, cancelled: &|| talk.ended() };
            let out = self.host.tool(&talk.tool, &call);
            let reply = talk.finish(out.text, out.failed);
            // Kept if nobody was there to be told: they may still come back.
            if reply.is_some() || talk.ended() {
                lock(&self.talks).remove(&talk.token);
            }
            if let Some(reply) = reply {
                self.reply(reply);
            }
        });
    }
}
