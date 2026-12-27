//! The process that stays: the engine, the person's stop, and who is asking.

use std::io::{BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use asking::{About, Chat, Done, Program};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Outcome};
use serde_json::{Value, json};

use crate::link::{self, Want};
use crate::question::{IN_CHAT, PATIENCE, Through};
use crate::stop::Stop;
use crate::tools;
use crate::work::Work;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What agents and people hear while it is being exchanged for another version.
const UPDATING: &str = "thirdhand is being updated, so nothing was done. Try again in a few seconds.";
const GO_ON: &str = "Let agents use this computer's apps again?";
const GO_BACK: &str = "Go back to the version of thirdhand before this one?";
/// How long an update waits for a moment without calls or questions.
const LULL: Duration = Duration::from_secs(20);

/// The platform's own window for questions: where the person answers, and no program can.
pub trait Window: Send + Sync {
    /// Puts a question to the person, and gives what they said. Closes it when `over` is true, which
    /// also happens when they take too long.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said;

    /// Asks the person about thirdhand itself; true only if they said yes. It closes in the same way.
    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool;

    /// What the system doesn't let thirdhand do yet, without which nothing works. Asked before each call.
    fn missing(&self) -> Option<&'static str> {
        None
    }
}

/// The other end of a connection, as the system knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Peer {
    /// Its process, if the platform could tell.
    pub process: Option<u32>,
    /// A name for the process that no other can come to have, where the platform has one: on the Mac its audit token.
    pub token: Option<[u8; 32]>,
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
    stop: Stop,
    work: Work,
    /// What the next agent to use a tool is told besides.
    news: Mutex<Option<String>>,
    /// How many have connected.
    connections: AtomicU64,
    /// How long a question waits in our own window, and in a chat.
    patience: Duration,
    in_chat: Duration,
}

impl Host {
    /// A host that notes the person's stop in this file.
    pub fn new(engine: Engine, window: Box<dyn Window>, who: Box<dyn Who>, note: PathBuf) -> Host {
        let stop = Stop::new(note, &engine);
        let connections = AtomicU64::new(1);
        let (work, news) = (Work::default(), Mutex::default());
        let (patience, in_chat) = (PATIENCE, IN_CHAT);
        Host { engine, window, who, stop, work, news, connections, patience, in_chat }
    }

    /// Has the person's stop reach the other copies on this computer too, by their notes. Each copy has one of its
    /// own, because a yes to go on is for one copy, and mustn't take away what stops another.
    pub fn stopping_also(mut self, others: Vec<PathBuf>) -> Host {
        self.stop.others = others;
        self
    }

    /// Has questions wait for less than [`PATIENCE`] in the window, and than [`IN_CHAT`] in a chat.
    /// Never for more.
    pub fn waiting_at_most(self, patience: Duration, in_chat: Duration) -> Host {
        Host { patience: patience.min(PATIENCE), in_chat: in_chat.min(IN_CHAT), ..self }
    }

    /// Has the next answer to a tool begin with this, once: that it went back to the version before, for one.
    pub fn tell_once(self, news: String) -> Host {
        Host { news: Mutex::new(Some(news)), ..self }
    }

    /// The person's stop. It holds even where it can't be noted. False if another copy couldn't be told.
    pub fn stop(&self) -> bool {
        self.stop.everywhere(&self.engine)
    }

    /// Notes a stop again before this process ends, since any program can take the note away. The platform calls this too
    /// when the system ends it. An error if the next process wouldn't know of the stop.
    pub fn keep_stop(&self) -> Result<(), &'static str> {
        self.stop.keep()
    }

    /// Looks for the note again, which another copy may have written: the platform calls this when something
    /// changed beside it. That the note is gone means nothing here, since any program can take it away.
    pub fn look_at_note(&self) {
        self.stop.look(&self.engine);
    }

    /// Whether the person has stopped everything.
    pub fn is_stopped(&self) -> bool {
        self.stop.is_on()
    }

    /// Asks the person, who may be surprised by it: any program can want this.
    fn confirmed(&self, heading: &str, words: &str) -> bool {
        let words = format!("{words} Allow only if it was you who asked for this just now.");
        in_time(self.patience, &|| false, |over| self.window.confirm(heading, &words, over)) == Some(true)
    }

    /// Lets nothing new begin once nothing is being done, if the person agrees where they have to.
    fn leave(&self, want: Want, by: Option<u32>) -> Result<Instant, &'static str> {
        if want == Want::Back {
            let _asks = self.work.begin().ok_or(UPDATING)?;
            if !self.confirmed(GO_BACK, "The newer one may protect you from more.") {
                return Err("the person didn't agree to go back");
            }
        }
        let busy = "an agent is using this computer just now, or a question is open";
        let left = self.work.close(LULL, self.patience * 2, by).ok_or(busy)?;
        self.keep_stop().inspect_err(|_| self.work.open(left)).map(|()| left)
    }

    /// Goes on, if the person says so.
    fn resume(&self) -> Result<&'static str, &'static str> {
        if !self.is_stopped() {
            return Ok("not stopped");
        }
        let _asks = self.work.begin().ok_or(UPDATING)?;
        let times = self.stop.times();
        if !self.confirmed(GO_ON, "You stopped it.") {
            return Err("the person kept it stopped");
        }
        // Another copy may have stopped this one by writing the note again, which the platform needn't have heard of.
        self.look_at_note();
        self.stop.end(&self.engine, times)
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
        let updating;
        let result = match want {
            Want::Mcp => {
                if link::answer(&mut to, Ok("")).is_ok() {
                    let number = self.connections.fetch_add(1, Ordering::Relaxed);
                    asking::serve(&Client { host: self, peer, number }, from, to);
                }
                return Served::Done;
            }
            Want::Status if self.is_stopped() => Ok("stopped"),
            Want::Status => match self.work.closed_by() {
                None => Ok("ready"),
                Some(by) => {
                    let by = by.map_or("a program".to_owned(), |by| format!("process {by}"));
                    updating =
                        format!("updating: {by} asked for it, and until it is done no agent is served");
                    Ok(&*updating)
                }
            },
            Want::Version => Ok(VERSION),
            Want::Stop if self.stop() => Ok("stopped"),
            Want::Stop => Err("stopped, but another copy of thirdhand on this computer couldn't be told"),
            Want::Resume => self.resume(),
            Want::Leave | Want::Back => {
                let left = self.leave(want, peer.process);
                let _ = link::answer(&mut to, left.map(|_| "nothing is being done"));
                if let Ok(left) = left {
                    while asking::line(&mut from).is_some() {}
                    self.work.open(left);
                }
                return Served::Done;
            }
            Want::Quit => self.keep_stop().map(|()| "ended"),
        };
        let _ = link::answer(&mut to, result);
        if want == Want::Quit && result.is_ok() { Served::Quit } else { Served::Done }
    }

    /// Carries out a tool.
    fn tool(&self, tool: &Tool, call: &Call<'_>) -> Outcome {
        match tool {
            Tool::Look { app, file, filter } => {
                self.engine.look(call, app.as_deref(), file.as_deref(), filter.as_deref())
            }
            Tool::Act { app, steps } => self.engine.act(call, app, steps),
        }
    }

    fn window(&self) -> OwnWindow<'_> {
        OwnWindow(&*self.window, self.patience)
    }
}

/// The host, for whoever is at the other end of one connection.
struct Client<'h> {
    host: &'h Host,
    peer: Peer,
    /// Names this connection.
    number: u64,
}

impl Program for Client<'_> {
    type Use = Tool;
    type Caller = Calls;

    /// The extension says that the tools use the person's apps, so that PurePoint holds them to the level the
    /// person chose, whatever the program that starts us is called.
    fn about(&self) -> About {
        About {
            name: "thirdhand",
            title: "Third Hand",
            version: VERSION,
            instructions: tools::INSTRUCTIONS,
            tools: tools::list(),
            extensions: json!({"dev.purepoint/computer-use": {}}),
        }
    }

    fn read(&self, tool: &str, given: &Value) -> Option<Result<Tool, String>> {
        Tool::read(tool, given)
    }

    /// Rules are only taken from a client that speaks for the person. Of anyone else the connection is the job, since
    /// nobody says when its job ends, or keeps an "always".
    fn caller(&self, says: &str, given: Option<&Value>) -> Result<Calls, String> {
        let Known { mut caller, speaks_for_person } = self.host.who.is(&self.peer, says);
        if speaks_for_person {
            // A rule that was left out could have been a "never".
            let read = given.map_or_else(|| Err("`dev.purepoint/caller` is missing.".into()), Caller::read);
            let read = read.map_err(|why| {
                format!("The rules for this agent can't be read, so nothing is done. {why}")
            })?;
            caller = Caller { own: caller.layers, ..read };
        } else {
            caller.job = Some(format!("connection {}", self.number));
            caller.until_closed = true;
        }
        Ok(Calls { caller, speaks_for_person })
    }

    fn run(&self, what: &Tool, caller: Calls, chat: &Chat<'_, Calls>) -> Done {
        let running = self.host.work.begin().ok_or(UPDATING);
        let ready = running.and_then(|running| self.host.window.missing().map_or(Ok(running), Err));
        let _running = match ready {
            Ok(running) => running,
            Err(why) => return Done { text: why.into(), failed: true, used: None },
        };
        let through = Through {
            chat,
            in_chat: self.host.in_chat,
            window: self.host.window(),
            newest: Mutex::default(),
        };
        let asks = chat.says_it_asks() && caller.speaks_for_person;
        let person: &dyn Ask = if asks { &through } else { &through.window };
        let call = Call { caller: caller.caller, person, cancelled: &|| chat.ended() };
        let mut out = self.host.tool(what, &call);
        if let Some(news) = self.host.news.lock().unwrap_or_else(PoisonError::into_inner).take() {
            out.text = format!("{news}\n\n{}", out.text);
        }
        // Only who sent rules hears of them.
        let used = Some(out.used).filter(|_| caller.speaks_for_person);
        Done { text: out.text, failed: out.failed, used }
    }
}

/// Who calls, with the rules for this one call.
#[derive(Debug)]
pub(crate) struct Calls {
    pub(crate) caller: Caller,
    pub(crate) speaks_for_person: bool,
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
