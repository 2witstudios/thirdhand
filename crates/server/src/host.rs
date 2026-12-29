//! The process that stays: the engine, the person's stop, and who is asking.

use std::io::{BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use asking::{About, Chat, Done, Program};
use engine::guard::{Ask, Question, Said};
use engine::hands::App;
use engine::rules::{Caller, Level, Whose};
use engine::{Call, Engine};
use serde_json::{Value, json};

use crate::link::{self, Want};
use crate::question::{IN_CHAT, OwnWindow, PATIENCE, TOO_LONG, Through, in_time};
use crate::stop::Stop;
use crate::tools;
use crate::who::{Calls, Known, Peer, Who};
use crate::work::Work;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What agents and people hear while it is being exchanged for another version, or ends.
const UPDATING: &str =
    "thirdhand is being updated or ended, so nothing was done. Try again in a few seconds.";
const GO_ON: &str = "Let agents use this computer's apps again?";
/// The most rules and layers that a stranger's agent can have. Each may be looked at for each of the others.
const MOST_RULES: usize = 500;
/// How long an update waits for a moment without calls or questions.
const LULL: Duration = Duration::from_secs(20);

/// The platform's own window for questions: where the person answers, and no program can.
pub trait Window: Send + Sync {
    /// Puts a question to the person, and gives what they said. Closes it when `over` is true, which
    /// also happens when they take too long. The window counts no time itself, but asks `over` every now and then.
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said;

    /// Asks the person about thirdhand itself; true only if they said yes. It closes in the same way.
    fn confirm(&self, heading: &str, words: &str, over: &dyn Fn() -> bool) -> bool;

    /// Whether the person's focus is in the question that stands there. As long as it is, the time for an answer doesn't
    /// run out: whoever answers with keys, or has it read out, needs longer.
    fn reached(&self) -> bool {
        false
    }

    /// The same as [`Ask::allows`]: whether the system lets us use this app, or what the agent hears if not.
    fn allows(&self, _app: &App, _level: Level, _over: &dyn Fn() -> bool) -> Result<bool, String> {
        Ok(false)
    }

    /// What the system lets us use, for the person to read, where it can be less than every app.
    fn allowed(&self) -> Option<String> {
        None
    }

    /// What the person has to know if their stop key doesn't work. Looked at anew only if no agent is `at_work`, since the
    /// key may be gone for a moment while it is.
    fn stop_key(&self, _at_work: bool) -> Option<&'static str> {
        None
    }

    /// The version that `Want::Back` leads to, if one is kept. The person is asked about just that one.
    fn before(&self) -> Option<String> {
        None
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

    /// What the person has to know if their stop key doesn't work.
    pub fn stop_key(&self) -> Option<&'static str> {
        self.window.stop_key(self.work.running() > 0)
    }

    /// Goes on, once the person has said so: with their own hand, in a window that no program can press.
    pub fn go_on(&self) -> Result<&'static str, &'static str> {
        // Another copy may have stopped this one by writing the note again, which the platform needn't have heard of.
        self.look_at_note();
        self.stop.end(&self.engine, self.stop.times())
    }

    /// Whether agents are served, and below that what the system lets us use, if the platform says so.
    fn status(&self) -> String {
        let updating = |by| format!("updating: {by} asked for it, and until it is done no agent is served");
        let served = self.work.closed_by().map_or("ready".to_owned(), updating);
        let served = if self.is_stopped() { "stopped".to_owned() } else { served };
        let lost = self.stop_key().map(str::to_owned);
        [Some(served), lost, self.window.allowed()].into_iter().flatten().collect::<Vec<_>>().join("\n")
    }

    /// Asks the person, who may be surprised by it: any program can want this.
    fn confirmed(&self, heading: &str, words: &str) -> bool {
        let words = format!("{words} Allow only if it was you who asked for this just now.");
        let ends = || self.work.ends();
        let ask = |over: &dyn Fn() -> bool| self.window.confirm(heading, &words, over);
        in_time(&*self.window, self.patience, &ends, ask) == Ok(true) && !ends()
    }

    /// Lets nothing new begin once nothing is being done, if the person agrees where they have to. Says to what.
    fn leave(&self, want: Want, by: Option<u32>) -> Result<(Instant, String), &'static str> {
        let mut said = "nothing is being done".to_owned();
        if want == Want::Back {
            let _asks = self.work.begin().ok_or(UPDATING)?;
            let before = self.window.before().ok_or("no version from before is kept")?;
            let words = format!("This one is {VERSION}. The newer of the two may protect you from more.");
            if !self.confirmed(&format!("Change thirdhand to version {before}?"), &words) {
                return Err("the person didn't agree to go back");
            }
            said = before;
        }
        let busy = "an agent is using this computer just now, or a question is open";
        let left = self.work.close(LULL, self.patience * 2, by).ok_or(busy)?;
        self.keep_stop().inspect_err(|_| self.work.open(left)).map(|()| (left, said))
    }

    /// Goes on, if the person says so. They may also have let agents go on in another window by then.
    fn resume(&self) -> Result<&'static str, &'static str> {
        if !self.is_stopped() {
            return Ok("not stopped");
        }
        let _asks = self.work.begin().ok_or(UPDATING)?;
        let times = self.stop.times();
        let yes = self.confirmed(GO_ON, "You stopped it.");
        // Another copy may have stopped this one meanwhile.
        self.look_at_note();
        let still = self.is_stopped().then_some("nobody allowed it, so it stays stopped");
        if yes { self.stop.end(&self.engine, times) } else { still.map_or(Ok("not stopped"), Err) }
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
        let status;
        let result = match want {
            Want::Mcp => {
                if link::answer(&mut to, Ok("")).is_ok() {
                    let number = self.connections.fetch_add(1, Ordering::Relaxed);
                    let told = AtomicBool::new(false);
                    asking::serve(&Client { host: self, peer, number, told }, from, to);
                }
                return Served::Done;
            }
            Want::Status => {
                status = self.status();
                Ok(&*status)
            }
            Want::Version => Ok(VERSION),
            Want::Stop if self.stop() => Ok("stopped"),
            Want::Stop => Err("stopped, but another copy of thirdhand on this computer couldn't be told"),
            Want::Resume => self.resume(),
            Want::Leave | Want::Back => {
                let left = self.leave(want, peer.process);
                let said = left.as_ref().map(|(_, said)| &**said).map_err(|why| *why);
                let _ = link::answer(&mut to, said);
                if let Ok((left, _)) = left {
                    while asking::line(&mut from).is_some() {}
                    self.work.open(left);
                }
                return Served::Done;
            }
            Want::Quit => self.keep_stop().inspect(|()| self.work.end()).map(|()| "ended"),
        };
        let _ = link::answer(&mut to, result);
        if want == Want::Quit && result.is_ok() { Served::Quit } else { Served::Done }
    }
}

/// The host, for whoever is at the other end of one connection.
struct Client<'h> {
    host: &'h Host,
    peer: Peer,
    /// Names this connection.
    number: u64,
    /// Whether it has heard that the stop key doesn't work.
    told: AtomicBool,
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

    /// Whoever speaks for the person says all the rules. Those of anyone else count beside this computer's own, so they
    /// can only make it stricter. Their connection is the job, since nobody says when it ends, or keeps an "always".
    fn caller(&self, says: &str, given: Option<&Value>) -> Result<Calls, String> {
        let Known { mut caller, speaks_for_person } = self.host.who.is(&self.peer, says);
        // A rule that was left out could have been a "never".
        let missing = || speaks_for_person.then(|| Err("`dev.purepoint/caller` is missing.".to_owned()));
        let few = |sent: Caller| {
            let all: usize = sent.layers.iter().map(|l| l.rules.len() + 1).sum();
            if speaks_for_person || all <= MOST_RULES {
                Ok(sent)
            } else {
                Err("They are too many.".to_owned())
            }
        };
        let sent = given.map(|given| Caller::read(given).and_then(few)).or_else(missing).transpose();
        let sent =
            sent.map_err(|why| format!("The rules for this agent can't be read, so nothing is done. {why}"))?;
        caller.own = std::mem::take(&mut caller.layers);
        if let Some(sent) = sent.clone().filter(|_| speaks_for_person) {
            caller = Caller { own: caller.own, ..sent };
        } else {
            caller.layers = sent.map_or_else(Vec::new, |sent| sent.layers);
            caller.agent = Some(Whose::Connection(self.number));
            caller.job = Some(format!("connection {}", self.number));
            caller.until_closed = true;
        }
        let known = Known { caller, speaks_for_person };
        Ok(Calls { known, says: says.to_owned(), given: given.cloned() })
    }

    fn why_elsewhere(&self) -> String {
        self.host.who.why(&self.peer)
    }

    fn run(&self, what: &Tool, calls: Calls, chat: &Chat<'_, Calls>) -> Done {
        let failed = |text| Done { text, failed: true, used: None };
        let Some(_running) = self.host.work.begin() else { return failed(UPDATING.into()) };
        let Calls { known: mut caller, says, given } = calls;
        // Before anything else: until it is known whose it is, its rules only make it stricter.
        let over = || chat.ended() || self.host.is_stopped();
        if !caller.speaks_for_person && self.host.who.waits(&self.peer, &over) {
            match self.caller(&says, given.as_ref()) {
                Ok(calls) => caller = calls.known,
                Err(why) => return failed(why),
            }
        }
        // Before anything is done. This call is one of those that run.
        let lost = self.host.window.stop_key(self.host.work.running() > 1);
        let told = self.told.swap(lost.is_some(), Ordering::Relaxed);
        // Who asks in the chat and is told of the window has a question that is too long.
        let speaks = caller.speaks_for_person;
        let tells = |most| chat.asks_elsewhere(speaks.then_some(TOO_LONG), most);
        let through = Through {
            chat,
            in_chat: self.host.in_chat,
            window: OwnWindow(&*self.host.window, self.host.patience, &tells),
            newest: Mutex::default(),
        };
        let asks = chat.says_it_asks() && speaks;
        let person: &dyn Ask = if asks { &through } else { &through.window };
        let sent = !caller.caller.layers.is_empty();
        let call =
            Call { caller: caller.caller, person, cancelled: &|| chat.ended() || self.host.work.ends() };
        let engine = &self.host.engine;
        let mut out = match what {
            Tool::Look { app, file, filter } => {
                engine.look(&call, app.as_deref(), file.as_deref(), filter.as_deref())
            }
            Tool::Act { app, steps } => engine.act(&call, app, steps),
        };
        if let Some(lost) = lost.filter(|_| !told) {
            out.text = format!("Tell the person: {lost}\n\n{}", out.text);
        }
        if let Some(news) = self.host.news.lock().unwrap_or_else(PoisonError::into_inner).take() {
            out.text = format!("{news}\n\n{}", out.text);
        }
        // Only who sent rules hears of them.
        let used = Some(out.used).filter(|_| sent);
        Done { text: out.text, failed: out.failed, used }
    }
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
            let mut keys = given.as_object().into_iter().flat_map(|given| given.keys());
            if let Some(odd) = keys.find(|k| !known.contains(&k.as_str())) {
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
