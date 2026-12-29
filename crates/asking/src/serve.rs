//! One client: its requests in, the answers out, several at once.

use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::Scope;
use std::time::Duration;

use serde_json::{Value, json};

use crate::chat::Chat;
use crate::question::{Talk, Waiting};
use crate::rests::Back;
use crate::rpc::{
    self, Client, INVALID_PARAMS, INVALID_REQUEST, Kind, Message, NO_SUCH_METHOD, Request, Wrong,
};
use crate::tells::{Reply, Tells};
use crate::{About, Done, NOT_KNOWN, Program, lines};

/// More at once than any agent has use for.
const MOST: usize = 32;

/// How long a question elsewhere waits for the client to be told of it.
const NEWS: Duration = Duration::from_millis(100);

/// How long the program may look for why it asks elsewhere.
const WHY: Duration = Duration::from_secs(1);

/// Uses of tools with what each was given, by a number of their own.
type Open<U, C> = HashMap<u64, (Arc<Talk<C>>, Arc<U>)>;

/// Serves one client until it is gone, and what it asked for has ended.
pub fn serve(program: &impl Program, from: impl BufRead, to: impl Write + Send + 'static) {
    Connection::new(program, Box::new(to)).serve(from);
}

type Queue<C> = VecDeque<(Arc<Talk<C>>, Tells)>;

/// A connected client.
struct Connection<'p, P: Program> {
    program: &'p P,
    about: About,
    out: Mutex<Box<dyn Write + Send>>,
    /// Tools in use, by the request that waits for the answer.
    calls: Mutex<HashMap<String, Arc<Talk<P::Caller>>>>,
    /// All that aren't over, by a number of their own.
    talks: Mutex<Open<P::Use, P::Caller>>,
    /// What the client is still to be told of, and whether a thread is at it.
    news: Mutex<(bool, Queue<P::Caller>)>,
    /// What an older client said when it began.
    began: Mutex<Option<Client>>,
    count: AtomicU64,
    chance: RandomState,
}

fn failed(text: &str) -> Done {
    Done { text: text.to_owned(), failed: true, ..Done::default() }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<'p, P: Program> Connection<'p, P> {
    fn new(program: &'p P, out: Box<dyn Write + Send>) -> Connection<'p, P> {
        Connection {
            program,
            about: program.about(),
            out: Mutex::new(out),
            calls: Mutex::default(),
            talks: Mutex::default(),
            news: Mutex::new((false, Queue::new())),
            began: Mutex::default(),
            count: AtomicU64::new(1),
            chance: RandomState::new(),
        }
    }

    /// Serves until the client is gone, and what it asked for has ended.
    fn serve(&self, mut from: impl BufRead) {
        std::thread::scope(|scope| {
            while let Some(line) = lines::line(&mut from) {
                if line.trim_ascii().is_empty() {
                    continue;
                }
                match serde_json::from_slice(&line) {
                    Ok(m) if lines::same_key_twice(&line) => {
                        let id = Some(&m["id"]).filter(|id| id.is_string() || id.is_number());
                        self.refuse(
                            id.unwrap_or(&Value::Null),
                            INVALID_REQUEST,
                            "The same key stands in it twice",
                        );
                    }
                    // The protocol of March 2025 had several in one line.
                    Ok(Value::Array(all)) if !all.is_empty() => all.iter().for_each(|m| self.take(scope, m)),
                    Ok(m) => self.take(scope, &m),
                    Err(_) => self.send(&rpc::error(&Value::Null, -32700, "Not JSON", None)),
                }
            }
            // Whoever asked is gone: nothing more is done for them.
            for (talk, _) in lock(&self.talks).values() {
                talk.end();
            }
        });
    }

    fn send(&self, message: &Value) {
        // If nobody is there any more, reading ends as well.
        let _ = lines::say(&mut *lock(&self.out), message);
    }

    fn next(&self) -> u64 {
        self.count.fetch_add(1, Ordering::Relaxed)
    }

    /// Something no other agent on this connection can guess: a number, hashed with a key that the
    /// system drew at random.
    fn token(&self) -> String {
        let n = self.next();
        [0, 1].map(|half| format!("{:016x}", self.chance.hash_one((n, half)))).concat()
    }

    fn refuse(&self, id: &Value, code: i32, why: &str) {
        self.send(&rpc::error(id, code, why, None));
    }

    fn reply(&self, reply: Reply) {
        let line = self.line(reply);
        self.send(&line);
    }

    /// A reply as it goes out. Its request has had its answer then.
    fn line(&self, reply: Reply) -> Value {
        let (waiting, kind, result) = match reply {
            Reply::Ask { waiting, result } => (waiting, Kind::InputRequired, result),
            Reply::Done { waiting, done } => {
                let content = json!([{"type": "text", "text": done.text}]);
                let mut result = json!({"content": content, "isError": done.failed});
                if let Some(used) = done.used {
                    result["_meta"][rpc::USED] = json!(used);
                }
                if let Some(over) = done.over {
                    result["_meta"][rpc::OVER] = json!(over);
                }
                (waiting, Kind::Complete, result)
            }
        };
        lock(&self.calls).remove(&waiting.id.to_string());
        rpc::result(&self.about, &waiting.id, waiting.modern, kind, result)
    }

    /// Tells a client of a call that goes on, one after another. On a thread of its own: a client that doesn't read would
    /// keep the call from hearing the person's stop, the window from coming, and the app from everyone. There is one such
    /// thread at a time, or each question would leave another behind.
    fn tell<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>, talk: &Arc<Talk<P::Caller>>, tells: Tells) {
        let mut waiting = lock(&self.news);
        waiting.1.retain(|(talk, was)| match was {
            Tells::Asks(_) => !talk.ended(),
            Tells::Elsewhere { count, .. } => talk.wants(count),
            // The newest of a question says it all.
            Tells::Ended(id, _) => !matches!(&tells, Tells::Ended(new, _) if new == id),
        });
        waiting.1.push_back((Arc::clone(talk), tells));
        let idle = !std::mem::replace(&mut waiting.0, true);
        drop(waiting);
        let all = || while self.tell_next(scope) {};
        // If the system gives no thread, it has to be this one.
        if idle && std::thread::Builder::new().spawn_scoped(scope, all).is_err() {
            all();
        }
    }

    /// Whether there was anything to tell. It may have to wait until the client reads again, and be out of date then.
    fn tell_next<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>) -> bool {
        let mut waiting = lock(&self.news);
        let next = waiting.1.pop_front();
        waiting.0 = next.is_some();
        drop(waiting);
        let Some((talk, tells)) = next else { return false };
        let news = match &tells {
            Tells::Asks(_) => None,
            Tells::Ended(id, how) => Some(rpc::ended(id, how.word())),
            Tells::Elsewhere { count, why, most, .. } => {
                let why = why.map_or_else(|| self.why_elsewhere(scope), str::to_owned);
                Some(rpc::elsewhere(&count.0, count.1, self.about.name, &why, most.as_secs()))
            }
        };
        let mut out = lock(&self.out);
        let (line, _told) = match tells {
            Tells::Asks(reply) => {
                let reply = talk.goes(reply);
                if let Some(Reply::Done { .. }) = reply {
                    lock(&self.talks).remove(&talk.number);
                }
                (reply.map(|reply| self.line(reply)), None)
            }
            Tells::Ended(..) => (news, None),
            Tells::Elsewhere { count, told, .. } => (news.filter(|_| talk.wants(&count)), Some(told)),
        };
        let _ = line.map(|line| lines::say(&mut *out, &line));
        true
    }

    /// Why it is asked elsewhere. All other news waits for this, so not for long.
    fn why_elsewhere<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>) -> String {
        let (tell, found) = channel();
        let find = move || drop(tell.send(self.program.why_elsewhere()));
        let _ = std::thread::Builder::new().spawn_scoped(scope, find);
        found.recv_timeout(WHY).unwrap_or_else(|_| NOT_KNOWN.to_owned())
    }

    fn take<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>, message: &Value) {
        match rpc::read(message) {
            Ok(Message::Request(request)) => self.answer(scope, request),
            Ok(Message::Cancelled(id)) => {
                let talk = lock(&self.calls).remove(&id.to_string());
                // One whose question is open has had its answer, and is still what the client means.
                let open =
                    || lock(&self.talks).values().find(|(t, _)| t.asked(&id)).map(|(t, _)| Arc::clone(t));
                if let Some(talk) = talk.or_else(open) {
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
        let done = |kind, result| self.send(&rpc::result(&self.about, &id, modern, kind, result));
        let about = about.or_else(|| lock(&self.began).clone());
        match (method.as_str(), about) {
            ("initialize", _) => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = rpc::LEGACY.iter().find(|v| **v == asked).unwrap_or(&rpc::LEGACY[0]);
                // They can be asked only the old way, which isn't spoken here: the window asks instead.
                let about = Client { name: rpc::name(&params["clientInfo"]), ..Client::default() };
                *lock(&self.began) = Some(about);
                let result = json!({"protocolVersion": version, "capabilities": rpc::capabilities(&self.about),
                    "serverInfo": rpc::server(&self.about), "instructions": self.about.instructions});
                self.send(&rpc::result(&self.about, &id, false, Kind::Complete, result));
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
                let result = json!({"supportedVersions": rpc::versions(), "capabilities": rpc::capabilities(&self.about),
                    "instructions": self.about.instructions});
                done(Kind::Lasting, result);
            }
            ("tools/list", _) => done(Kind::Lasting, json!({"tools": self.about.tools})),
            ("tools/call", Some(about)) => {
                let token = &params["_meta"]["progressToken"];
                let news = (token.is_string() || token.is_number()).then(|| (token.clone(), 0));
                self.call(scope, Waiting { id, modern, news }, &params, &about);
            }
            _ => self.refuse(&id, NO_SUCH_METHOD, "Method not found"),
        }
    }

    /// Uses a tool, or goes on with one that was waiting for the client's user.
    fn call<'s, 'e>(&'s self, scope: &'s Scope<'s, 'e>, waiting: Waiting, params: &Value, about: &Client) {
        let what = match self.program.read(params["name"].as_str().unwrap_or_default(), &params["arguments"])
        {
            None => return self.refuse(&waiting.id, INVALID_PARAMS, "Unknown tool"),
            Some(Err(text)) => {
                return self.reply(Reply::Done { waiting, done: failed(&text) });
            }
            Some(Ok(what)) => what,
        };
        let key = waiting.id.to_string();
        if lock(&self.calls).contains_key(&key) {
            return self.refuse(&waiting.id, INVALID_REQUEST, "That `id` is in use");
        }
        let caller = self.program.caller(&about.name, params["_meta"].get(rpc::CALLER));
        if let Some(token) = params.get("requestState") {
            let token = token.as_str().unwrap_or_default();
            // Only the request that was asked about can be gone on with, and only once.
            let known = |good: &dyn Fn(&Talk<P::Caller>) -> bool| {
                lock(&self.talks).values().find(|(t, w)| **w == what && good(t)).map(|(t, _)| Arc::clone(t))
            };
            let known = known(&|t| t.holds(token)).or_else(|| known(&|t| t.knew(token)));
            let Some(talk) = known else {
                return self.refuse(
                    &waiting.id,
                    INVALID_PARAMS,
                    "Nothing is waiting under that `requestState`. It may be from before a restart, so it isn't \
                     known whether anything was done. Look before you try again.",
                );
            };
            lock(&self.calls).insert(key.clone(), Arc::clone(&talk));
            let caller = caller.map(|caller| {
                let rests = self.program.rests(&caller);
                (caller, rests)
            });
            match talk.resume(token, waiting, &params["inputResponses"], caller) {
                Back::Goes => {}
                Back::Told(reply) => {
                    lock(&self.talks).remove(&talk.number);
                    self.reply(reply);
                }
                Back::Refused(waiting) => {
                    lock(&self.calls).remove(&key);
                    let why = "This doesn't fit the question that is open or rests. Nothing has changed.";
                    let data = Some(json!({rpc::REFUSED: true}));
                    self.send(&rpc::error(&waiting.id, INVALID_PARAMS, why, data));
                }
            }
            return;
        }
        let caller = match caller {
            Ok(caller) => caller,
            Err(why) => return self.reply(Reply::Done { waiting, done: failed(&why) }),
        };
        let mut talks = lock(&self.talks);
        // One whose question rests does nothing. How many there are is for the program to say.
        let at_work =
            |talks: &Open<P::Use, P::Caller>| talks.values().filter(|(t, _)| !t.is_resting()).count();
        if at_work(&talks) >= MOST {
            // Answers nobody came back for make room first.
            talks.retain(|_, (t, _)| !t.kept());
        }
        let full = at_work(&talks) >= MOST;
        drop(talks);
        if full {
            let done = failed("Too many calls at once. Wait for one to finish.");
            return self.reply(Reply::Done { waiting, done });
        }
        let rests = about.rests && self.program.rests(&caller);
        let (talk, what) = (Arc::new(Talk::new(self.next(), waiting, rests)), Arc::new(what));
        lock(&self.calls).insert(key, Arc::clone(&talk));
        lock(&self.talks).insert(talk.number, (Arc::clone(&talk), Arc::clone(&what)));
        let (asks, plans) = (about.asks, about.plans);
        scope.spawn(move || {
            let (token, send) = (|| self.token(), |tells| self.tell(scope, &talk, tells));
            let tell = |count, why, most| {
                let (told, heard) = channel();
                self.tell(scope, &talk, Tells::Elsewhere { count, why, most, told });
                // Before the person is asked, if that is quick.
                let _ = heard.recv_timeout(NEWS);
            };
            let chat = Chat { talk: &talk, asks, plans, token: &token, send: &send, tell: &tell };
            // Without an answer the agent would wait for ever, and the call would keep its place.
            let run = AssertUnwindSafe(|| self.program.run(&what, caller, &chat));
            let out = catch_unwind(run).unwrap_or_else(|_| {
                failed("Something went wrong in here, so it isn't known whether this was done. Look before you try again.")
            });
            let reply = talk.finish(out);
            // Kept if nobody was there to be told: they may still come back.
            let over = reply.is_some() || talk.ended();
            // It counts as open until the client has taken it, or one that doesn't read could have calls without end. So one
            // that has as many open as it may can hear that there are too many if it sends the next at that very moment.
            if let Some(reply) = reply {
                self.reply(reply);
            }
            if over {
                lock(&self.talks).remove(&talk.number);
            }
        });
    }
}
