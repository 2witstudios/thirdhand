//! What an agent starts: it passes lines on between the agent and the process that stays, for as long as the agent is
//! there. The process that stays may be another one meanwhile, after an update or when it came to grief.

use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use asking::{line, say};
use serde_json::{Value, json};

use crate::link::{self, Want};

/// What an agent hears of a call that was under way when the process that stays ended. Never asked for again by us:
/// it may have been done.
const LOST: &str =
    "thirdhand ended before it answered, so it isn't known whether this was done. Look before you try again.";

/// How long the process that stays may take to answer when an agent is joined to it. It may be starting.
const GREETING: Duration = Duration::from_secs(8);

/// The agent's side.
struct Agent<W> {
    /// Where its answers go.
    out: W,
    /// What it asked for and has no answer to yet.
    waiting: HashMap<String, Value>,
    /// Whether the process that stays has ended.
    gone: bool,
}

type Shared<W> = Arc<Mutex<Agent<W>>>;

fn lock<W>(agent: &Shared<W>) -> MutexGuard<'_, Agent<W>> {
    agent.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<W: Write> Agent<W> {
    fn fail(&mut self, id: &Value, why: &str) {
        let error = json!({"code": -32603, "message": why});
        let _ = say(&mut self.out, &json!({"jsonrpc": "2.0", "id": id, "error": error}));
    }
}

/// Joins an agent to the process that stays, until the agent is gone. `join` finds that process, and starts it if need
/// be. If it ends, the next thing the agent asks for joins the next one: not sooner, since a person may have ended it, and
/// not for what a client says by itself.
/// The caller then ends its own process: that closes the link, which is how the other side learns that nobody is asking
/// any more.
pub fn relay<R, W>(
    (asks, out): (impl Read + Send + 'static, impl Write + Send + 'static),
    mut join: impl FnMut() -> Result<(R, W), String> + Send + 'static,
) -> Result<(), String>
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    let agent = Arc::new(Mutex::new(Agent { out, waiting: HashMap::new(), gone: false }));
    let (over, is_over) = channel();
    let mut to = joined(join()?, None, &agent, &over)?;
    std::thread::spawn(move || {
        let (mut asks, mut hello) = (BufReader::new(asks), None);
        while let Some(mut text) = line(&mut asks) {
            text.push(b'\n');
            let message: Value = serde_json::from_slice(&text).unwrap_or_default();
            let method = message["method"].as_str().unwrap_or_default();
            let id = Some(&message["id"]).filter(|id| !method.is_empty() && !id.is_null());
            let gone = lock(&agent).gone;
            if gone && method == "ping" {
                let pong = id.map(|id| json!({"jsonrpc": "2.0", "id": id, "result": {}}));
                pong.iter().for_each(|pong| drop(say(&mut lock(&agent).out, pong)));
                continue;
            }
            if gone && id.is_none() && !message.is_array() {
                continue;
            }
            if gone {
                match join().and_then(|host| joined(host, hello.as_deref(), &agent, &over)) {
                    Ok(next) => to = next,
                    Err(why) => {
                        id.iter().for_each(|id| lock(&agent).fail(id, &why));
                        continue;
                    }
                }
            }
            if method == "initialize" {
                hello = Some(text.clone());
            }
            let mut agent = lock(&agent);
            if method == "notifications/cancelled" {
                agent.waiting.remove(&message["params"]["requestId"].to_string());
            }
            if let Some(id) = id {
                if agent.gone {
                    agent.fail(id, LOST);
                    continue;
                }
                agent.waiting.insert(id.to_string(), id.clone());
            }
            drop(agent);
            // If this fails, whoever listens there notices too, and says so to the agent.
            let _ = to.write_all(&text).and_then(|()| to.flush());
        }
        let _ = over.send(());
    });
    let _ = is_over.recv();
    Ok(())
}

/// Begins with a process that stays: has it know the agent as the one before did, and passes on what it answers. Gives
/// back where to write to.
fn joined<R: Read + Send + 'static, W: Write + Send + 'static>(
    (from, mut to): (R, W),
    hello: Option<&[u8]>,
    agent: &Shared<impl Write + Send + 'static>,
    over: &Sender<()>,
) -> Result<W, String> {
    let (tell, told) = channel();
    let hello = hello.map(<[u8]>::to_vec);
    // On a thread of its own: one that hangs would keep the agent, and us once the agent is gone.
    std::thread::spawn(move || {
        let mut from = BufReader::new(from);
        let mut greeted = link::ask(Want::Mcp, &mut from, &mut to).map(drop);
        if let (Ok(()), Some(hello)) = (&greeted, hello) {
            // The agent has had its answer, from the one before.
            let _ = to.write_all(&hello).and_then(|()| to.flush());
            greeted = line(&mut from).map(drop).ok_or_else(|| LOST.to_owned());
        }
        let _ = tell.send(greeted.map(|()| (from, to)));
    });
    let (mut from, to) =
        told.recv_timeout(GREETING).map_err(|_| "thirdhand's background process doesn't answer")??;
    lock(agent).gone = false;
    let (agent, over) = (Arc::clone(agent), over.clone());
    std::thread::spawn(move || {
        while let Some(mut text) = line(&mut from) {
            text.push(b'\n');
            let answer: Value = serde_json::from_slice(&text).unwrap_or_default();
            let mut agent = lock(&agent);
            agent.waiting.remove(&answer["id"].to_string());
            if agent.out.write_all(&text).and_then(|()| agent.out.flush()).is_err() {
                // Nobody hears it any more.
                let _ = over.send(());
                return;
            }
        }
        let mut agent = lock(&agent);
        agent.gone = true;
        for id in std::mem::take(&mut agent.waiting).into_values() {
            agent.fail(&id, LOST);
        }
    });
    Ok(to)
}
