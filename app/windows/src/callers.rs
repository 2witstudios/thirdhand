//! Who is calling. PurePoint speaks for the person if it is the installed one, serves their own PurePoint, and they said
//! yes to that once, in thirdhand's own window. Everyone else is asked about there. `docs/questions.md`, part 5.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use server::{Host, Known, Peer, Strangers, Who};
use windows_hands::pipe::{self, Pipe, Unclear};
use windows_hands::programs::{self, Client};
use windows_hands::question::{Pressed, confirm};
use windows_hands::{kept, person, signed};

/// The first version of PurePoint that joins thirdhand itself, and takes a yes that only the person can give from its app
/// alone. Before that any program without an agent behind it passed for the person. Set last, to the published version
/// that was tried.
const SINCE: Option<[u16; 3]> = None;
/// Under this name the yes is kept: the program that it was given to.
const KEPT: &str = "speaks-for-the-person";
/// How long the person is asked.
const PATIENCE: Duration = Duration::from_secs(60);
/// How long the end of a call can go unnoticed while another one asks.
const LOOK: Duration = Duration::from_millis(30);

pub(crate) const HEADING: &str = "Let PurePoint answer for you from now on?";
pub(crate) const WORDS: &str = "What PurePoint says you allowed counts, with its level, its rules, its “Never ask me” and \
    your phones. It asks you in its chat then, and not in this window. You can take that back in thirdhand’s settings.";

/// Which PurePoint can speak for the person.
pub(crate) struct Wanted {
    /// Where it is installed.
    pub(crate) program: PathBuf,
    /// The pipe of the person's own.
    pub(crate) pipe: String,
    pub(crate) since: Option<[u16; 3]>,
}

impl Wanted {
    /// The one that belongs to this account. Nothing here goes by the environment, which an agent can make up.
    pub(crate) fn here() -> Option<Wanted> {
        let program = programs::local()?.join("PurePoint").join("pu-engine.exe");
        let home = programs::profile()?;
        // As PurePoint names it: `naming.rs` in its `pu-transport`.
        let folder = home.join(".pu");
        let folder = programs::resolved(&folder).unwrap_or(folder);
        let mut place = folder.join("daemon.sock").into_os_string().into_string().ok()?;
        place.get_mut(..1)?.make_ascii_uppercase();
        let hash: String = signed::hash(place.as_bytes())?[..8].iter().map(|b| format!("{b:02x}")).collect();
        Some(Wanted { program, pipe: format!(r"\\.\pipe\purepoint-{hash}-daemon"), since: SINCE })
    }

    /// Why this program isn't the person's PurePoint, or that it is.
    fn judge(&self, client: &Client) -> Judged {
        self.weigh(client.number, &|| client.file(), &|| programs::version(&self.program), &|| {
            pipe::serves(&self.pipe)
        })
    }

    fn weigh(
        &self,
        number: u32,
        file: &dyn Fn() -> Option<PathBuf>,
        version: &dyn Fn() -> Option<[u16; 3]>,
        serves: &dyn Fn() -> Result<Option<u32>, Unclear>,
    ) -> Judged {
        let is_it = || file().is_some_and(|file| programs::same(&file, &self.program));
        if !is_it() {
            let old = format!("{}.old-", self.program.display()).to_lowercase();
            let is_old = file().is_some_and(|file| file.to_string_lossy().to_lowercase().starts_with(&old));
            return if is_old { Judged::No(OLD.to_owned()) } else { Judged::Stranger };
        }
        let Some(since) = self.since else {
            return Judged::No(
                "no version of PurePoint for Windows is trusted with your answers yet".to_owned(),
            );
        };
        if version().is_none_or(|version| version < since) {
            let [a, b, c] = since;
            return Judged::No(format!(
                "this PurePoint is too old to ask you in its chat on Windows. PurePoint {a}.{b}.{c} can"
            ));
        }
        match serves() {
            // The file was the one that runs only if it still has that name.
            Ok(Some(who)) if who == number && is_it() => Judged::Yes,
            Ok(Some(who)) if who != number => Judged::No(ELSEWHERE.to_owned()),
            _ => Judged::Unclear,
        }
    }
}

const OLD: &str = "PurePoint was updated, and the one from before still runs. Restart PurePoint, then it can ask you in \
    its chat";
const ELSEWHERE: &str = "this PurePoint isn't the one of your own account's folder";
const UNCLEAR: &str = "Windows doesn't say just now whether this is your own PurePoint";
const NOT_YET: &str =
    "PurePoint may ask you in its chat only once you have allowed that in thirdhand's own window";
const NO: &str = "you didn't let PurePoint ask you in its chat. thirdhand's settings can change that";

#[derive(Clone, PartialEq, Eq, Debug)]
enum Judged {
    Yes,
    /// Some other program, which hears nothing of PurePoint.
    Stranger,
    No(String),
    /// Can't be told now, so it isn't believed, and is looked at again with the next call.
    Unclear,
}

/// What the person said to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Leave {
    Yes,
    /// Until thirdhand ends.
    No,
    Unasked,
}

/// One connection.
struct End {
    client: Client,
    judged: Mutex<Judged>,
    /// Whether the person has been asked for it.
    asked: AtomicBool,
}

type Asks = Box<dyn Fn(&dyn Fn() -> bool) -> Pressed + Send + Sync>;

/// Everyone who is connected, and what the person said. Copies are the same.
#[derive(Clone)]
pub(crate) struct Callers(Arc<All>);

struct All {
    wanted: Option<Wanted>,
    kept: String,
    asks: Asks,
    ends: Mutex<Vec<([u8; 32], Arc<End>)>>,
    joined: AtomicU64,
    /// What they said, and whether they are being asked.
    said: Mutex<(Leave, bool)>,
    answered: Condvar,
}

/// Known as long as this is there.
pub(crate) struct Joined {
    callers: Callers,
    pub(crate) token: [u8; 32],
}

impl Drop for Joined {
    fn drop(&mut self) {
        lock(&self.callers.0.ends).retain(|(token, _)| *token != self.token);
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Callers {
    pub(crate) fn here() -> Callers {
        let asks = |over: &dyn Fn() -> bool| {
            // Whoever is at a locked PC may be somebody else.
            if person::is_locked() { Pressed::Unseen } else { confirm(HEADING, WORDS, over) }
        };
        Callers::new(Wanted::here(), KEPT, Box::new(asks))
    }

    /// These are for the tests too, which have a PurePoint of their own.
    pub(crate) fn new(wanted: Option<Wanted>, kept: &str, asks: Asks) -> Callers {
        // Read once: what another program writes there later counts only for the next start.
        let was = kept::read(kept).map(PathBuf::from);
        let still = wanted.as_ref().zip(was).is_some_and(|(now, was)| programs::same(&now.program, &was));
        Callers(Arc::new(All {
            wanted,
            kept: kept.to_owned(),
            asks,
            ends: Mutex::default(),
            joined: AtomicU64::new(0),
            said: Mutex::new((if still { Leave::Yes } else { Leave::Unasked }, false)),
            answered: Condvar::new(),
        }))
    }

    /// Notes who is there, right as they join. Nothing if that can't be told: then they stay a stranger.
    pub(crate) fn joins(&self, pipe: &Pipe) -> Option<Joined> {
        let client = Client::of(pipe)?;
        let mut token = [0; 32];
        token[..12].copy_from_slice(&client.name());
        // Each connection is looked at by itself.
        token[12..20].copy_from_slice(&self.0.joined.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        let end = End { client, judged: Mutex::new(Judged::Unclear), asked: AtomicBool::new(false) };
        lock(&self.0.ends).push((token, Arc::new(end)));
        Some(Joined { callers: self.clone(), token })
    }

    fn end(&self, peer: &Peer) -> Option<Arc<End>> {
        let token = peer.token?;
        lock(&self.0.ends).iter().find(|(name, _)| *name == token).map(|(_, end)| Arc::clone(end))
    }

    /// Looked at once for each connection, unless nothing could be told.
    fn judged(&self, end: &End) -> Judged {
        let Some(wanted) = &self.0.wanted else { return Judged::Stranger };
        if !end.client.runs() {
            return Judged::Stranger;
        }
        let mut judged = lock(&end.judged);
        if *judged == Judged::Unclear {
            *judged = wanted.judge(&end.client);
        }
        judged.clone()
    }

    /// What the person said. Nothing if there is no PurePoint here that it could be about.
    pub(crate) fn leave(&self) -> Option<Leave> {
        let leave = lock(&self.0.said).0;
        let there = self.0.wanted.as_ref().is_some_and(|wanted| wanted.program.exists());
        (there || leave == Leave::Yes).then_some(leave)
    }

    /// The person said yes. If it can't be kept they are asked again after the next start.
    pub(crate) fn give(&self) {
        let Some(wanted) = &self.0.wanted else { return };
        lock(&self.0.said).0 = Leave::Yes;
        let _ = kept::write(&self.0.kept, &wanted.program.to_string_lossy());
    }

    /// They take it back. It counts from now on, also for what is being done, and only then is it taken off the disk.
    pub(crate) fn take_back(&self, host: &Host) -> Result<(), &'static str> {
        lock(&self.0.said).0 = Leave::No;
        host.begin_anew();
        let gone = kept::forget(&self.0.kept);
        gone.then_some(()).ok_or(
            "PurePoint can’t answer for you any more. But Windows didn’t let that be written down, so once thirdhand \
             has started again it can. Take it back again then.",
        )
    }
}

impl Who for Callers {
    fn is(&self, peer: &Peer, says: &str) -> Known {
        let mut known = Strangers.is(peer, says);
        // What they said last: it may be taken back in between.
        let is_it = || self.end(peer).is_some_and(|end| self.judged(&end) == Judged::Yes);
        if lock(&self.0.said).0 == Leave::Yes && is_it() && lock(&self.0.said).0 == Leave::Yes {
            // Its rules come with each call. This computer has none of its own beside them.
            known.caller.layers.clear();
            known.speaks_for_person = true;
        }
        known
    }

    /// Asks the person, the first time that their PurePoint needs it. Those that come meanwhile wait for the same answer.
    fn waits(&self, peer: &Peer, tells: &dyn Fn(Duration), over: &dyn Fn() -> bool) -> bool {
        let Some(end) = self.end(peer) else { return false };
        if over() || self.judged(&end) != Judged::Yes {
            return false;
        }
        let mut said = lock(&self.0.said);
        loop {
            match *said {
                (Leave::Yes, _) => return true,
                (Leave::No, _) => return false,
                (Leave::Unasked, false) => break,
                (Leave::Unasked, true) if over() => return false,
                (Leave::Unasked, true) => {
                    if !end.asked.swap(true, Ordering::SeqCst) {
                        tells(PATIENCE);
                    }
                    said = self.0.answered.wait_timeout(said, LOOK).unwrap_or_else(PoisonError::into_inner).0;
                }
            }
        }
        // That nobody answered isn't a no. But they aren't asked with each call.
        if end.asked.swap(true, Ordering::SeqCst) {
            return false;
        }
        said.1 = true;
        drop(said);
        tells(PATIENCE);
        let began = Instant::now();
        // In the settings they can say it as well.
        let said = || lock(&self.0.said).0 != Leave::Unasked;
        let pressed = (self.0.asks)(&|| over() || said() || began.elapsed() >= PATIENCE);
        match pressed {
            Pressed::Allow => self.give(),
            Pressed::Dont => lock(&self.0.said).0 = Leave::No,
            // It couldn't be shown, so with the next call it is tried again.
            Pressed::Unseen => end.asked.store(false, Ordering::SeqCst),
            _ => {}
        }
        let mut said = lock(&self.0.said);
        said.1 = false;
        self.0.answered.notify_all();
        said.0 == Leave::Yes
    }

    fn why(&self, peer: &Peer) -> String {
        let judged = self.end(peer).map_or(Judged::Stranger, |end| self.judged(&end));
        let says = match (judged, lock(&self.0.said).0) {
            (Judged::Stranger, _) => return Strangers.why(peer),
            (Judged::No(why), _) => return why,
            (Judged::Unclear, _) => UNCLEAR,
            (Judged::Yes, Leave::No) => NO,
            (Judged::Yes, _) => NOT_YET,
        };
        says.to_owned()
    }
}

#[cfg(test)]
#[path = "../tests/unit/callers.rs"]
mod tests;
