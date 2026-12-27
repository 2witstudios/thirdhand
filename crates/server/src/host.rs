//! The process that stays: the engine, the person's stop, and who is asking.

use std::collections::HashSet;
use std::io::{BufReader, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use asking::{About, Chat, Done, Program};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Outcome};
use serde_json::{Value, json};

use crate::link::{self, Want};
use crate::question::{IN_CHAT, PATIENCE, Through};
use crate::tools;

/// The platform's own window for questions: where the person answers, and no program can.
pub trait Window: Send + Sync {
    /// Puts a question to the person, and gives what they said. Closes it when `over` is true, which
    /// also happens when they take too long.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said;

    /// Asks the person who stopped thirdhand whether agents may go on; true only if they said yes. It
    /// closes in the same way.
    fn resume(&self, over: &dyn Fn() -> bool) -> bool;
}

/// The longest that "for this job" holds for a client that isn't known.
const A_JOB: Duration = Duration::from_secs(12 * 60 * 60);

/// The other end of a connection, as the system knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Peer {
    /// Its process, if the platform could tell.
    pub process: Option<u32>,
}

/// Says who an agent is.
pub trait Who: Send + Sync {
    /// Who is at the other end. `says` is what it calls itself, which proves nothing.
    fn is(&self, peer: &Peer, says: &str) -> Known;
}

/// What is known of whoever is calling.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// What the engine goes by. For one that speaks for the person its layers are this computer's own, beside those
    /// that come with each call.
    pub caller: Caller,
    /// Whether what comes through the client in the person's name is the person's: their answers, and the rules of its
    /// agents. Any program can write either, so this is never taken from what the client says. What it takes to know
    /// is in `docs/questions.md`.
    pub speaks_for_person: bool,
}

/// Nobody is known: everyone is asked about, in the platform's own window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Strangers;

impl Who for Strangers {
    fn is(&self, _: &Peer, says: &str) -> Known {
        let caller = Caller { name: says.to_owned(), ..Caller::at(Level::Ask) };
        Known { caller, speaks_for_person: false }
    }
}

/// How serving a connection ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Served {
    /// The other end is gone, or has its answer.
    Done,
    /// The person wants the whole process to end.
    Quit,
}

/// Everything the process that stays has.
pub struct Host {
    engine: Engine,
    window: Box<dyn Window>,
    who: Box<dyn Who>,
    /// There while the person has stopped everything, so that starting again doesn't undo it.
    note: PathBuf,
    stopped: AtomicBool,
    /// How many have connected.
    connections: AtomicU64,
    /// How long a question waits in our own window, and in a chat.
    patience: Duration,
    in_chat: Duration,
}

impl Host {
    /// A host that notes the person's stop in this file.
    pub fn new(engine: Engine, window: Box<dyn Window>, who: Box<dyn Who>, note: PathBuf) -> Host {
        // A note that can't be looked for may be there.
        let stopped = note.try_exists().unwrap_or(true);
        engine.stop(stopped);
        let stopped = AtomicBool::new(stopped);
        let connections = AtomicU64::new(1);
        Host { engine, window, who, note, stopped, connections, patience: PATIENCE, in_chat: IN_CHAT }
    }

    /// Has questions wait for less than [`PATIENCE`] in the window, and than [`IN_CHAT`] in a chat.
    /// Never for more.
    pub fn waiting_at_most(self, patience: Duration, in_chat: Duration) -> Host {
        Host { patience: patience.min(PATIENCE), in_chat: in_chat.min(IN_CHAT), ..self }
    }

    /// The person's stop. It holds even where it can't be noted.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.engine.stop(true);
        let _ = self.note.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&self.note, "");
    }

    /// Whether the person has stopped everything.
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Goes on, if the person says so.
    fn resume(&self) -> Result<&'static str, &'static str> {
        if !self.is_stopped() {
            return Ok("not stopped");
        }
        if in_time(self.patience, &|| false, |over| self.window.resume(over)) != Some(true) {
            return Err("the person kept it stopped");
        }
        if std::fs::remove_file(&self.note).is_err() && self.note.try_exists().unwrap_or(true) {
            return Err("the note that it is stopped couldn't be removed");
        }
        self.stopped.store(false, Ordering::SeqCst);
        self.engine.stop(false);
        Ok("resumed")
    }

    /// Serves one connection until it ends. What an agent asked for ends with it.
    pub fn serve(&self, from: impl Read, to: impl Write + Send + 'static, peer: Peer) -> Served {
        let (mut from, mut to) = (BufReader::new(from), to);
        let Some(first) = asking::line(&mut from) else { return Served::Done };
        let want = match link::wanted(&first) {
            Ok(want) => want,
            Err(why) => {
                let _ = link::answer(&mut to, Err(why));
                return Served::Done;
            }
        };
        let result = match want {
            Want::Mcp => {
                if link::answer(&mut to, Ok("")).is_ok() {
                    let number = self.connections.fetch_add(1, Ordering::Relaxed);
                    asking::serve(&Client { host: self, peer, number, since: SystemTime::now() }, from, to);
                }
                return Served::Done;
            }
            Want::Status => Ok(if self.is_stopped() { "stopped" } else { "ready" }),
            Want::Stop => {
                self.stop();
                Ok("stopped")
            }
            Want::Resume => self.resume(),
            Want::Quit => Ok("ended"),
        };
        let _ = link::answer(&mut to, result);
        if want == Want::Quit { Served::Quit } else { Served::Done }
    }

    /// Carries out a tool. Whatever happens, there is an answer.
    fn tool(&self, tool: &Tool, call: &Call<'_>) -> Outcome {
        let run = || match tool {
            Tool::Look { app, file, filter } => {
                self.engine.look(call, app.as_deref(), file.as_deref(), filter.as_deref())
            }
            Tool::Act { app, steps } => self.engine.act(call, app, steps),
        };
        catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| Outcome {
            text: "thirdhand itself failed at this, and may have done part of it. Look before going on."
                .into(),
            failed: true,
            ..Outcome::default()
        })
    }

    fn window(&self) -> OwnWindow<'_> {
        OwnWindow(&*self.window, self.patience)
    }
}

/// The host, for whoever is at the other end of one connection.
struct Client<'h> {
    host: &'h Host,
    peer: Peer,
    /// Names this connection, with when it began.
    number: u64,
    since: SystemTime,
}

impl Program for Client<'_> {
    type Use = Tool;
    type Caller = Result<Calls, String>;

    /// The extension says that the tools use the person's apps, so that PurePoint holds them to the level the
    /// person chose, whatever the program that starts us is called.
    fn about(&self) -> About {
        About {
            name: "thirdhand",
            title: "Third Hand",
            version: env!("CARGO_PKG_VERSION"),
            instructions: tools::INSTRUCTIONS,
            tools: tools::list(),
            extensions: json!({"dev.purepoint/computer-use": {}}),
        }
    }

    fn read(&self, tool: &str, given: &Value) -> Option<Result<Tool, String>> {
        Tool::read(tool, given)
    }

    /// Rules are only taken from a client that speaks for the person. Of anyone else the connection is the job: "for
    /// this job" holds until that program is gone, and never longer than [`A_JOB`], since nobody says when its job ends, or keeps an "always".
    fn caller(&self, says: &str, given: Option<&Value>) -> Result<Calls, String> {
        let Known { mut caller, speaks_for_person } = self.host.who.is(&self.peer, says);
        let given = given.filter(|_| speaks_for_person);
        let mut theirs = None;
        if let Some(given) = given {
            let own = std::mem::take(&mut caller.layers);
            caller = Caller::read(given)?;
            let rules = caller.layers.iter().flat_map(|l| &l.rules).chain(&caller.kept);
            theirs = Some(rules.map(|r| r.id.clone()).collect());
            caller.layers.extend(own);
        } else if !speaks_for_person {
            // By the clock on the wall, which goes on while the computer sleeps. Set back, it is another job each time.
            let part = self.since.elapsed().map_or_else(
                |back| format!("{:?}", back.duration()),
                |t| (t.as_secs() / A_JOB.as_secs()).to_string(),
            );
            caller.job = Some(format!("connection {}, {part}", self.number));
        }
        Ok(Calls { caller, speaks_for_person, theirs })
    }

    fn run(&self, what: &Tool, caller: Result<Calls, String>, chat: &Chat<'_>) -> Done {
        let caller = match caller {
            Ok(caller) => caller,
            // A rule that was left out could have been a "never".
            Err(why) => {
                let text = format!("The rules for this agent can't be read, so nothing was done. {why}");
                return Done { text, failed: true, used: None };
            }
        };
        let job = caller.caller.job.is_some();
        let through = Through { chat, in_chat: self.host.in_chat, window: self.host.window(), job };
        let asks = chat.says_it_asks() && caller.speaks_for_person;
        let person: &dyn Ask = if asks { &through } else { &through.window };
        let call = Call { caller: caller.caller, person, cancelled: &|| chat.ended() };
        let out = self.host.tool(what, &call);
        let used = caller.theirs.map(|theirs| {
            let mut used = out.used;
            used.retain(|id, _| theirs.contains(id));
            used
        });
        Done { text: out.text, failed: out.failed, used }
    }
}

/// Who calls, with the rules for this one call.
#[derive(Debug)]
struct Calls {
    caller: Caller,
    speaks_for_person: bool,
    /// The names of those that came with the call, which hears how often each counted. This computer's own stay here.
    theirs: Option<HashSet<String>>,
}

/// The platform's window, which no longer counts once the time is up.
pub(crate) struct OwnWindow<'a>(&'a dyn Window, Duration);

impl Ask for OwnWindow<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        in_time(self.1, over, |over| self.0.ask(question, over)).unwrap_or(Said::Nothing)
    }
}

/// Asks, and takes only what came before the time was up.
fn in_time<T>(
    most: Duration,
    over: &dyn Fn() -> bool,
    ask: impl FnOnce(&dyn Fn() -> bool) -> T,
) -> Option<T> {
    let began = Instant::now();
    let late = || began.elapsed() >= most;
    let said = ask(&|| over() || late());
    (!late()).then_some(said)
}

/// A tool with what it was given.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Tool {
    Look { app: Option<String>, file: Option<String>, filter: Option<String> },
    Act { app: String, steps: Value },
}

impl Tool {
    /// Nothing if there is no such tool. An error is one for the agent to put right.
    pub(crate) fn read(name: &str, given: &Value) -> Option<Result<Tool, String>> {
        let known: &[&str] = match name {
            "look" => &["app", "file", "filter"],
            "act" => &["app", "steps"],
            _ => return None,
        };
        let text = |key: &str| match given.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{key}` has to be text. Nothing was done.")),
        };
        let read = || {
            let empty = serde_json::Map::new();
            let given_keys = given.as_object().unwrap_or(&empty).keys();
            if let Some(odd) = given_keys.into_iter().find(|k| !known.contains(&k.as_str())) {
                let odd: String = odd.chars().filter(|c| !c.is_control()).take(40).collect();
                return Err(format!("`{name}` has no `{odd}`. Nothing was done."));
            }
            if name == "look" {
                return Ok(Tool::Look { app: text("app")?, file: text("file")?, filter: text("filter")? });
            }
            let app = text("app")?.filter(|a| !a.trim().is_empty());
            let app = app.ok_or("`act` needs `app`. Nothing was done.")?;
            Ok(Tool::Act { app, steps: given["steps"].clone() })
        };
        Some(read())
    }
}
