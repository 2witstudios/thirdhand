//! The person's stop. A note on the disk has it outlive this process, and reach the other copies on this computer.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use engine::Engine;

use crate::host::{Host, UPDATING};

const GO_ON: &str = "Let agents use this computer's apps again?";

pub(crate) struct Stop {
    /// There while this copy is stopped.
    note: PathBuf,
    /// The same for the other copies.
    pub(crate) others: Vec<PathBuf>,
    now: Mutex<Now>,
}

/// Held while it is stopped or goes on, so that neither gets into the other.
struct Now {
    stopped: bool,
    /// How often it was stopped.
    times: u64,
    /// When the note was last written, as far as is known here.
    noted: Option<SystemTime>,
}

impl Stop {
    pub(crate) fn new(note: PathBuf, engine: &Engine) -> Stop {
        // A note that can't be looked for may be there.
        let stopped = note.try_exists().unwrap_or(true);
        engine.stop(stopped);
        let now = Now { stopped, times: 0, noted: written(&note) };
        Stop { note, others: Vec::new(), now: Mutex::new(now) }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn is_on(&self) -> bool {
        self.now().stopped
    }

    pub(crate) fn times(&self) -> u64 {
        self.now().times
    }

    /// Stops this copy, and the others by their notes. False if one of those couldn't be told.
    pub(crate) fn everywhere(&self, engine: &Engine) -> bool {
        self.here(&mut self.now(), engine);
        // Each of them, also after one that couldn't be told.
        self.others.iter().filter(|note| write(note).is_err()).count() == 0
    }

    fn here(&self, now: &mut Now, engine: &Engine) {
        engine.stop(true);
        let _ = write(&self.note);
        *now = Now { stopped: true, times: now.times + 1, noted: written(&self.note) };
    }

    /// Ends every call that runs and all that was allowed for a job, and lets agents go on. While it is stopped all of that
    /// has ended already.
    pub(crate) fn once(&self, engine: &Engine) {
        let now = self.now();
        if !now.stopped {
            engine.stop(true);
            engine.stop(false);
        }
    }

    /// Stops this copy if its note is there, unless that is the note of a stop it knows of.
    pub(crate) fn look(&self, engine: &Engine) {
        let mut now = self.now();
        let known = now.stopped && written(&self.note) == now.noted;
        if !known && self.note.try_exists().unwrap_or(true) {
            self.here(&mut now, engine);
        }
    }

    /// Writes the note again, which any program can take away. An error if the next process wouldn't know of the stop.
    pub(crate) fn keep(&self) -> Result<(), &'static str> {
        let mut now = self.now();
        if now.stopped {
            write(&self.note)
                .map_err(|_| "the person stopped it, and that can't be noted for the next start")?;
            now.noted = written(&self.note);
        }
        Ok(())
    }

    /// Goes on, unless it was stopped more `times` than when the person was asked.
    pub(crate) fn end(&self, engine: &Engine, times: u64) -> Result<&'static str, &'static str> {
        let mut now = self.now();
        if now.times != times {
            return Err("it was stopped again meanwhile");
        }
        if std::fs::remove_file(&self.note).is_err() && self.note.try_exists().unwrap_or(true) {
            return Err("the note that it is stopped couldn't be removed");
        }
        now.stopped = false;
        engine.stop(false);
        Ok("resumed")
    }
}

impl Host {
    /// Goes on, if the person says so. They may also have let agents go on in another window by then.
    pub(crate) fn resume(&self) -> Result<&'static str, &'static str> {
        if !self.is_stopped() {
            return Ok("not stopped");
        }
        let _asks = self.work.begin().ok_or(UPDATING)?;
        let times = self.stop.times();
        let yes = self.confirmed(GO_ON, "You stopped it.", &|| false);
        // Another copy may have stopped this one meanwhile.
        self.look_at_note();
        let still = self.is_stopped().then_some("nobody allowed it, so it stays stopped");
        if yes { self.stop.end(&self.engine, times) } else { still.map_or(Ok("not stopped"), Err) }
    }

    /// The person's stop. It holds even where it can't be noted. False if another copy couldn't be told.
    pub fn stop(&self) -> bool {
        self.stop.everywhere(&self.engine)
    }

    /// Ends every call that runs and all that was allowed for a job. For when somebody who spoke for the person doesn't any
    /// more: the platform says so first, and then calls this.
    pub fn begin_anew(&self) {
        self.stop.once(&self.engine);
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

    /// Goes on, once the person has said so: with their own hand, in a window that no program can press.
    pub fn go_on(&self) -> Result<&'static str, &'static str> {
        // Another copy may have stopped this one by writing the note again, which the platform needn't have heard of.
        self.look_at_note();
        self.stop.end(&self.engine, self.stop.times())
    }
}

fn written(note: &Path) -> Option<SystemTime> {
    note.metadata().and_then(|about| about.modified()).ok()
}

fn write(note: &Path) -> std::io::Result<()> {
    let _ = note.parent().map(std::fs::create_dir_all);
    // On Windows, emptying a note that is empty leaves its time as it was, and by that a copy knows a new stop.
    std::fs::File::create(note)?.set_modified(SystemTime::now())
}
