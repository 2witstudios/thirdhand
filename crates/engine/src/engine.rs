//! The front door: `look` and `act`, one agent at a time in each app.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;

use crate::clicks::Clicks;
use crate::find::Refs;
use crate::front::{Borrowed, OneFront};
use crate::guard::{Ask, Guard, Question, Said, Verdict};
use crate::hands::{App, Hands, Moment, Scope};
use crate::jobs::Jobs;
use crate::place::Place;
use crate::receipt::{Receipt, failed};
use crate::report;
use crate::rules::{Caller, Level};
use crate::run::Run;
use crate::step;
use crate::table::{Ruled, Table};
use crate::text::shown;
use crate::told::Told;
use crate::turns::{NoTurn, Turns};
use crate::watch::{Doubts, Watch};
use crate::whole;

/// How long to wait for what. None of these is a pause: each ends as soon as there is an answer.
#[derive(Clone, Debug)]
pub struct Limits {
    /// For a control that the step before is bringing up.
    pub appear: Duration,
    /// For an app to answer when it is read, which can take long the first time. Doing something is never
    /// tried twice.
    pub answer: Duration,
    /// For something that proves a step.
    pub prove: Duration,
    /// For options to show.
    pub unfold: Duration,
    /// Without any change, after which a window counts as finished.
    pub quiet: Duration,
    /// For a window to finish.
    pub settle: Duration,
    /// For a window that says it is busy.
    pub busy: Duration,
    /// For an app that was started to answer, then to show its window, and for a page to load what a step needs.
    pub open: Duration,
    /// How long the front may be borrowed.
    pub borrow: Duration,
    /// How long the person's hands have to be still before that, and before an app is started or a file opened, which can
    /// bring it in front though it isn't asked to. Whoever has paused for so long mostly goes on pausing.
    pub still: Duration,
    /// The same before opening, for one who doesn't pause that long in the time there is for it.
    pub gap: Duration,
    /// For their hands to be still.
    pub their_turn: Duration,
    /// For another agent to be done with an app.
    pub turn: Duration,
}

/// What is kept of the time to borrow the front, for giving it back.
const SPARED: Duration = Duration::from_millis(80);

impl Limits {
    /// How long something may take in front, from when the app is called forward.
    pub fn in_front(&self) -> Duration {
        self.borrow.saturating_sub(SPARED)
    }
}

impl Default for Limits {
    fn default() -> Limits {
        let ms = Duration::from_millis;
        Limits {
            appear: ms(600),
            answer: ms(5000),
            prove: ms(1000),
            unfold: ms(1000),
            quiet: ms(30),
            settle: ms(400),
            busy: ms(3000),
            open: ms(10_000),
            borrow: ms(250),
            still: ms(1000),
            gap: ms(350),
            their_turn: ms(10_000),
            turn: ms(60_000),
        }
    }
}

/// Who calls, and how to reach the person behind them.
pub struct Call<'a> {
    /// Who asks, as the server found out.
    pub caller: Caller,
    /// The person.
    pub person: &'a dyn Ask,
    /// Whether the agent has cancelled this or gone away.
    pub cancelled: &'a dyn Fn() -> bool,
}

/// A call that is under way.
pub(crate) struct Going<'a> {
    pub(crate) person: &'a dyn Ask,
    pub(crate) cancelled: &'a dyn Fn() -> bool,
    /// How often the person had stopped everything when it began.
    stops: u64,
}

/// What came of a call.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Outcome {
    /// What the agent reads.
    pub text: String,
    /// Whether it is marked as an error: something failed or was refused, or the list ended early.
    pub failed: bool,
    /// How each step ended that was started.
    pub receipts: Vec<Receipt>,
    /// When each of them began, for the log.
    pub began: Vec<Moment>,
    /// Each time the front was borrowed, for the log.
    pub borrowed: Vec<Borrowed>,
    /// The rules that let each thing through or stopped it, for the log.
    pub ruled: Vec<Ruled>,
    /// How often each rule counted that came with the call: what goes back to whoever keeps them.
    pub used: BTreeMap<String, u64>,
}

impl Outcome {
    pub(crate) fn error(text: impl Into<String>) -> Outcome {
        Outcome { text: text.into(), failed: true, ..Outcome::default() }
    }
}

/// What is kept about an app between calls: the numbers of its controls, and what they hold that it may not know of.
#[derive(Default)]
struct Chair {
    turns: Turns<(RefCell<Refs>, Doubts)>,
    /// Whether whoever has it waits for the person's answer.
    asking: AtomicBool,
}

/// The person, with a note at the chair while a question to them is open.
struct Asking<'a> {
    person: &'a dyn Ask,
    note: &'a AtomicBool,
}

impl Ask for Asking<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        self.note.store(true, Ordering::SeqCst);
        let said = self.person.ask(question, over);
        self.note.store(false, Ordering::SeqCst);
        said
    }

    fn newest(&self) -> Option<Caller> {
        self.person.newest()
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.person.allows(app, level, over)
    }
}

/// Turns look and act into work on a platform.
pub struct Engine {
    pub(crate) hands: Arc<dyn Hands + Send + Sync>,
    pub(crate) guard: Guard,
    pub(crate) limits: Limits,
    chairs: Mutex<HashMap<u64, Arc<Chair>>>,
    one_front: OneFront,
    pub(crate) clicks: Clicks,
    stopped: AtomicBool,
    jobs: Arc<Jobs>,
}

/// What was asked about isn't what would be done now.
pub(crate) const CHANGED: &str =
    "The window changed while the person was asked, so their yes was for something else.";

const BROKE_OFF: &str =
    "thirdhand itself failed at this, and may have done part of it. Look before going on.";

impl Engine {
    /// An engine for a platform.
    pub fn new(hands: Arc<dyn Hands + Send + Sync>, limits: Limits) -> Engine {
        let jobs = Arc::new(Jobs::new(Arc::clone(&hands)));
        Engine {
            hands,
            guard: Guard::default(),
            limits,
            chairs: Mutex::default(),
            one_front: OneFront::default(),
            clicks: Clicks::default(),
            stopped: AtomicBool::new(false),
            jobs,
        }
    }

    /// The person's stop: nothing more is done, in any app, until they resume. It ends every call that runs and all that
    /// was allowed for a job, for good.
    pub fn stop(&self, stopped: bool) {
        self.stopped.store(stopped, Ordering::SeqCst);
        if stopped {
            self.jobs.stop();
        }
    }

    pub(crate) fn halted(&self, call: &Going<'_>) -> Option<&'static str> {
        if self.stopped.load(Ordering::SeqCst) {
            return Some("Stopped by the person. Don't retry until they resume.");
        }
        if self.jobs.stops() != call.stops {
            return Some(
                "Stopped by the person while this ran. They let agents go on since, but not with this.",
            );
        }
        (call.cancelled)().then_some("Cancelled.")
    }

    /// Shows an app's window, opening the app or a file in it if asked. Without an app, lists them.
    pub fn look(
        &self,
        call: &Call<'_>,
        app: Option<&str>,
        file: Option<&str>,
        filter: Option<&str>,
    ) -> Outcome {
        let Some(name) = app.filter(|a| !a.trim().is_empty()) else {
            return self.ruled(call, |call, table| self.apps(call, table));
        };
        if file.is_some_and(|f| !full_path(f)) {
            return Outcome::error("`file` has to be a full path. An address isn't one. Nothing was done.");
        }
        self.ruled(call, |call, table| {
            let app = self.admitted(call, table, name)?;
            let (running, mut note) = (app.running, None);
            let slow = if running && file.is_none() { self.limits.answer } else { self.limits.open };
            let app = if running { app } else { self.open(call, table, name, (app, file), &mut note)? };
            self.seated(call, app, |call, mut watch, refs| {
                // Not while another agent is at work in it.
                if let Some(file) = file.filter(|_| running) {
                    let app = watch.app.clone();
                    watch.app = self.open(call, table, name, (app, Some(file)), &mut note).map_err(failed)?;
                }
                let mut seen = watch.read_by(Scope::Whole, watch.now() + slow)?;
                let mut told = Told::of(&seen, &watch.app, table);
                if let Some(page) = told.asks_for(filter) {
                    self.enter(call, table, &watch.app, &page).map_err(failed)?;
                    // It can have gone to another website in the meantime.
                    seen = watch.read(Scope::Whole)?;
                    told = Told::of(&seen, &watch.app, table);
                }
                table.read(&told);
                let mut refs = Refs::of(refs, table);
                refs.learn(&told, &seen);
                let app = &watch.app.name;
                let one = filter.and_then(whole::asks);
                let one = one.and_then(|asked| Some((asked, refs.numbered(asked.0, &told)?)));
                let text = match one {
                    Some((asked, c)) => whole::look(app, &told, c, &refs.line(c), asked),
                    None => report::look(app, &told, &refs.lines(&told), filter),
                };
                let _ = (!(call.cancelled)()).then(|| refs.tells(&told, &text));
                let _ = watch.listen(watch.now());
                let said = self.clicks.told(call, &watch.app, None);
                let notes = note.map(str::to_owned).into_iter().chain(said).map(|n| format!("{n}\n"));
                Ok(Outcome { text: notes.collect::<String>() + &text, ..Outcome::default() })
            })
        })
    }

    /// Does something by the rules that hold for this call. Whatever happens, there is an answer, and it says which rules
    /// counted.
    fn ruled(
        &self,
        call: &Call<'_>,
        work: impl FnOnce(&Going<'_>, &mut Table) -> Result<Outcome, String>,
    ) -> Outcome {
        let going = Going { person: call.person, cancelled: call.cancelled, stops: self.jobs.stops() };
        let mut table = Table::during(call.caller.clone(), &self.jobs, going.stops);
        let outcome = catch_unwind(AssertUnwindSafe(|| work(&going, &mut table)));
        let outcome = outcome.unwrap_or_else(|_| Err(BROKE_OFF.to_owned())).unwrap_or_else(Outcome::error);
        let (used, ruled) = table.used();
        Outcome { used, ruled, ..outcome }
    }

    /// Whether the agent may be in this app, or on this page of it. Asks the person if a rule says to.
    pub(crate) fn enter(
        &self,
        call: &Going<'_>,
        table: &mut Table,
        app: &App,
        place: &Place,
    ) -> Result<(), String> {
        loop {
            match self.guard.enters(table, app, place) {
                Ok(by) => {
                    table.note(0, &by, true);
                    return Ok(());
                }
                Err(Verdict::Never(no)) => return Err(table.refuse(0, no)),
                Err(Verdict::Ask(question)) => {
                    let what = question.what.clone();
                    let yes = self.guard.ask(call.person, table, question, &|| self.halted(call).is_some());
                    if let Some(why) = self.halted(call) {
                        return Err(why.to_owned());
                    }
                    // With each yes there is one thing less to ask.
                    yes.map_err(|no| format!("This was asked: {what}. {no}"))?;
                }
                Err(Verdict::Go(_)) => return Ok(()),
            }
        }
    }

    /// Does steps in an app, and answers with a receipt for each and the window as it is then.
    pub fn act(&self, call: &Call<'_>, app: &str, steps: &Value) -> Outcome {
        self.ruled(call, |call, table| {
            let steps = step::parse(steps)?;
            let found = self.admitted(call, table, app)?;
            if !found.running {
                return Err(format!("{} isn't running; `look` opens it.", shown(app)));
            }
            self.seated(call, found, |call, watch, refs| {
                let mut run = Run::new(watch, refs, call, &self.guard, table, &self.one_front)?;
                let first = run.told.clone();
                let mut receipts = run.all(&steps);
                // What came with a list of ours counts as new, also after the step that opened it.
                let was = run.before_last.clone().filter(|_| run.opened.is_empty());
                // Cancelled or gone: what was last seen has to do.
                let unseen = run.finish(was.as_ref().unwrap_or(&first)).err();
                let clicks = run.of_the_person(&mut receipts);
                let text = report::act(&run, &steps, &receipts, &clicks, &first, unseen);
                let _ = (!(call.cancelled)()).then(|| refs.borrow_mut().tells(&run.told, &text));
                // Also when what was done last only couldn't be seen: the rest was asked for, and isn't done.
                let early = receipts.len() < steps.len();
                let failed =
                    early || receipts.iter().any(|r| matches!(r, Receipt::Failed(_) | Receipt::Refused(_)));
                let borrowed = run.watch.borrowed.take();
                Ok(Outcome { text, failed, receipts, began: run.began, borrowed, ..Outcome::default() })
            })
        })
    }

    /// Runs `work` as the only one using the app.
    fn seated<T>(
        &self,
        call: &Going<'_>,
        app: App,
        work: impl FnOnce(&Going<'_>, Watch<'_>, &RefCell<Refs>) -> Result<T, Receipt>,
    ) -> Result<T, String> {
        let chair = {
            let mut chairs = self.chairs.lock().unwrap_or_else(PoisonError::into_inner);
            if chairs.len() > 50 {
                let running: Vec<u64> = self.hands.apps().iter().map(|a| a.run).collect();
                chairs.retain(|run, _| running.contains(run));
            }
            Arc::clone(chairs.entry(app.run).or_default())
        };
        let halt = || self.halted(call);
        let taken = chair.turns.take(self.limits.turn, &halt).map_err(|no| match no {
            NoTurn::Halted(why) => why.to_owned(),
            NoTurn::Taken => {
                let (app, asking) = (shown(&app.name), chair.asking.load(Ordering::SeqCst));
                let (more, when) = if asking {
                    (", and waits for the person to answer a question, which can take minutes", "later")
                } else {
                    ("", "when it is done")
                };
                format!("Another agent is using {app}{more}. Try again {when}.")
            }
        })?;
        chair.asking.store(false, Ordering::SeqCst);
        let Some((refs, doubts)) = taken.it() else {
            return Err("thirdhand lost its place. Try again.".to_owned());
        };
        let person = Asking { person: call.person, note: &chair.asking };
        let call = Going { person: &person, ..*call };
        let done = work(&call, Watch::new(self, app.clone(), &halt, doubts), refs);
        done.map_err(|no| [vec![words(no)], self.clicks.told(&call, &app, None)].concat().join(" "))
    }
}

/// `/a/b.txt`, or `C:\\a\\b.txt`.
fn full_path(file: &str) -> bool {
    let drive = file.as_bytes().get(1..3).is_some_and(|b| b[0] == b':' && (b[1] == b'\\' || b[1] == b'/'));
    file.starts_with(['/', '\\']) || drive
}

pub(crate) fn words(receipt: Receipt) -> String {
    match receipt {
        Receipt::Refused(r) | Receipt::Failed(r) | Receipt::Sent(r) => r.words,
        Receipt::Confirmed(_) => String::new(),
    }
}
