//! Who is calling. PurePoint speaks for the person if it is the installed one, serves their own PurePoint, and they said
//! yes to that once, in thirdhand's own window. Everyone else is asked about there. `docs/questions.md`, part 5.

use std::path::{Path, PathBuf};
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
/// that was tried. Until then none is believed.
const SINCE: Option<Version> = Some([0, 23, 1]);
/// Under this name the yes is kept: where the PurePoint is installed that it was given to.
const KEPT: &str = "speaks-for-the-person";
/// How long the person is asked.
const PATIENCE: Duration = if cfg!(test) { Duration::from_millis(200) } else { Duration::from_secs(60) };
/// How long the calls that ran have to say how far they came, once the yes is taken back.
const SAYS: Duration = Duration::from_secs(2);
/// How long the end of a call can go unnoticed while another one asks.
const LOOK: Duration = Duration::from_millis(30);

pub(crate) const HEADING: &str = "Let PurePoint answer for you from now on?";
pub(crate) const WORDS: &str = "What PurePoint says you allowed counts, with its level, its rules, its “Never ask me” and \
    your phones. It asks you in its chat then, and not in this window. You can take that back in thirdhand’s settings.";

type Version = [u16; 3];

/// Which PurePoint can speak for the person. An older one never joins, and starts `thirdhand mcp` instead.
pub(crate) struct Wanted {
    /// Where its daemon runs from. The first is where it is installed. The other is a copy that `pu` starts.
    pub(crate) programs: Vec<PathBuf>,
    /// The pipe of the person's own.
    pub(crate) pipe: String,
    pub(crate) since: Option<Version>,
}

impl Wanted {
    /// The one that belongs to this account. Nothing here goes by the environment, which an agent can make up.
    pub(crate) fn here() -> Option<Wanted> {
        let home = programs::profile()?;
        let folder = home.join(".pu");
        let folder = programs::resolved(&folder).unwrap_or(folder);
        let (installed, copy) = (programs::local()?.join("PurePoint"), folder.join("bin"));
        let programs = [installed, copy].map(|folder| folder.join("pu-engine.exe")).into();
        // As PurePoint names it: `naming.rs` in its `pu-transport`.
        let mut place = folder.join("daemon.sock").into_os_string().into_string().ok()?;
        place.get_mut(..1)?.make_ascii_uppercase();
        let hash: String = signed::hash(place.as_bytes())?[..8].iter().map(|b| format!("{b:02x}")).collect();
        Some(Wanted { programs, pipe: format!(r"\\.\pipe\purepoint-{hash}-daemon"), since: SINCE })
    }

    fn installed(&self) -> PathBuf {
        self.programs.first().cloned().unwrap_or_default()
    }

    /// Why this program isn't the person's PurePoint, or that it is.
    fn judge(&self, client: &Client) -> Judged {
        self.weigh(client.number, client.later, &|| client.file(), &programs::version, &|| {
            pipe::serves(&self.pipe)
        })
    }

    fn weigh(
        &self,
        number: u32,
        later: bool,
        file: &dyn Fn() -> Option<PathBuf>,
        version: &dyn Fn(&Path) -> Option<Version>,
        serves: &dyn Fn() -> Result<Option<u32>, Unclear>,
    ) -> Judged {
        let Some(runs) = file() else { return Judged::Unclear(UNCLEAR) };
        if !self.programs.iter().any(|program| programs::same(&runs, program)) {
            let (file, old) = (runs.to_string_lossy().to_lowercase(), |program: &PathBuf| {
                format!("{}.old-", program.display()).to_lowercase()
            });
            let is_old = self.programs.iter().any(|program| file.starts_with(&old(program)));
            if is_old {
                return Judged::No(OLD);
            }
            // Its installer lets people choose another folder. That is no reason to believe it, but they hear why.
            let named = runs.file_name().is_some_and(|name| name.eq_ignore_ascii_case("pu-engine.exe"));
            let is_theirs = named && serves() == Ok(Some(number));
            return if is_theirs { Judged::No(FOLDER) } else { Judged::Stranger };
        }
        if later {
            return Judged::No(CLOCK);
        }
        let Some(since) = self.since else { return Judged::No(NONE) };
        if version(&runs).is_none_or(|version| version < since) {
            return Judged::Older(since);
        }
        match serves() {
            // What was read is of the file that runs only if that still has its name: an update gives it another.
            Ok(Some(who)) if who == number && file() != Some(runs) => Judged::Unclear(UNCLEAR),
            Ok(Some(who)) if who == number => Judged::Yes,
            Ok(Some(_)) => Judged::No(ELSEWHERE),
            Ok(None) => Judged::Unclear(NOWHERE),
            Err(Unclear) => Judged::Unclear(UNCLEAR),
        }
    }
}

const OLD: &str = "PurePoint was updated, and the one from before still runs. Restart PurePoint, then it can ask you in \
    its chat";
const FOLDER: &str = "this PurePoint isn't in the folder that its installer suggests. Install it there, then it can ask you in \
    its chat";
const NONE: &str = "no version of PurePoint for Windows is trusted with your answers yet";
const ELSEWHERE: &str = "this PurePoint isn't the one of your own account's folder";
const NOWHERE: &str =
    "this PurePoint doesn't run from your own account's folder. That can be because HOME is set on this PC";
const CLOCK: &str = "this PC's clock was set back since PurePoint started. Restart PurePoint, then it can ask you in its chat";
const UNCLEAR: &str = "Windows doesn't say just now whether this is your own PurePoint";
const NOT_YET: &str =
    "PurePoint may ask you in its chat only once you have allowed that in thirdhand's own window";
const NO: &str = "you didn't let PurePoint ask you in its chat. thirdhand's settings can change that";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Judged {
    Yes,
    /// Some other program, which hears nothing of PurePoint.
    Stranger,
    No(&'static str),
    /// Its version is below this one, or it says none.
    Older(Version),
    /// Can't be told now, so it isn't believed, and is looked at again with the next call.
    Unclear(&'static str),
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
    pipe: Pipe,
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
    /// Held while they say so or take it back, so that neither gets into the other.
    changes: Mutex<()>,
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
        let still = wanted.as_ref().zip(was).is_some_and(|(now, was)| programs::same(&now.installed(), &was));
        Callers(Arc::new(All {
            wanted,
            kept: kept.to_owned(),
            asks,
            ends: Mutex::default(),
            joined: AtomicU64::new(0),
            said: Mutex::new((if still { Leave::Yes } else { Leave::Unasked }, false)),
            answered: Condvar::new(),
            changes: Mutex::default(),
        }))
    }

    /// Notes who is there, right as they join. Nothing if that can't be told: then they stay a stranger.
    pub(crate) fn joins(&self, pipe: &Pipe) -> Option<Joined> {
        let client = Client::of(pipe)?;
        let mut token = [0; 32];
        token[..12].copy_from_slice(&client.name());
        // Each connection is looked at by itself.
        token[12..20].copy_from_slice(&self.0.joined.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        let end = End {
            client,
            pipe: pipe.clone(),
            judged: Mutex::new(Judged::Unclear(UNCLEAR)),
            asked: AtomicBool::new(false),
        };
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
        if matches!(*judged, Judged::Unclear(_)) {
            *judged = wanted.judge(&end.client);
        }
        *judged
    }

    /// What the person said. Nothing if there is no PurePoint here that it could be about.
    pub(crate) fn leave(&self) -> Option<Leave> {
        let leave = lock(&self.0.said).0;
        let there = self.0.wanted.as_ref().is_some_and(|wanted| {
            wanted.since.is_some() && wanted.programs.iter().any(|program| program.exists())
        });
        (there || leave == Leave::Yes).then_some(leave)
    }

    /// The person said yes. If it can't be kept they are asked again after the next start.
    pub(crate) fn give(&self) {
        let Some(wanted) = &self.0.wanted else { return };
        let _changes = lock(&self.0.changes);
        lock(&self.0.said).0 = Leave::Yes;
        let _ = kept::write(&self.0.kept, &wanted.installed().to_string_lossy());
    }

    /// They take it back. It counts from now on, also for what is being done, and only then is it taken off the disk.
    pub(crate) fn take_back(&self, host: &Host) -> Result<(), &'static str> {
        let _changes = lock(&self.0.changes);
        lock(&self.0.said).0 = Leave::No;
        host.begin_anew();
        // PurePoint takes the open cards back once its connection closes. Before that a call that ran says how far it came.
        let ends: Vec<_> = lock(&self.0.ends).iter().map(|(_, end)| Arc::clone(end)).collect();
        std::thread::spawn(move || {
            std::thread::sleep(SAYS);
            let its = |end: &&Arc<End>| *lock(&end.judged) == Judged::Yes;
            ends.iter().filter(its).for_each(|end| end.pipe.close());
        });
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
            // It couldn't be shown, or its client gave up before the time was: with the next call it is tried again.
            Pressed::Unseen => end.asked.store(false, Ordering::SeqCst),
            Pressed::Nothing if began.elapsed() < PATIENCE => end.asked.store(false, Ordering::SeqCst),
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
            (Judged::Older([a, b, c]), _) => {
                return format!(
                    "this PurePoint is too old to ask you in its chat on Windows. PurePoint {a}.{b}.{c} can"
                );
            }
            (Judged::No(why), _) => why,
            (Judged::Unclear(why), _) => why,
            (Judged::Yes, Leave::No) => NO,
            (Judged::Yes, _) => NOT_YET,
        };
        says.to_owned()
    }
}

#[cfg(test)]
#[path = "../tests/unit/callers.rs"]
mod tests;
