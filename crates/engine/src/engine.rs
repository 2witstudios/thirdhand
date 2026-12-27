//! The front door: `look` and `act`, one agent at a time in each app.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;

use crate::deed::OFF;
use crate::find::Refs;
use crate::front::OneFront;
use crate::guard::{Ask, Case, Guard, Question, Said, Verdict};
use crate::hands::{Action, App, Hands, Kind, Scope};
use crate::place::Place;
use crate::receipt::{Receipt, failed};
use crate::report;
use crate::rules::{Caller, Rule};
use crate::run::Run;
use crate::step;
use crate::table::{Ruled, Table};
use crate::text::{clip, harmless, one_line, shown};
use crate::told::Told;
use crate::turns::{NoTurn, Turns};
use crate::view::View;
use crate::watch::{Borrowed, Doubts, Watch};

/// How long to wait for what. None of these is a pause: each ends as soon as there is an answer.
#[derive(Clone, Debug)]
pub struct Limits {
    /// For a control that the step before is bringing up.
    pub appear: Duration,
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
    /// For an app to open its window.
    pub open: Duration,
    /// How long the front may be borrowed.
    pub borrow: Duration,
    /// How long the person's hands have to be still before that.
    pub still: Duration,
    /// For their hands to be still.
    pub their_turn: Duration,
    /// For another agent to be done with an app.
    pub turn: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        let ms = Duration::from_millis;
        Limits {
            appear: ms(600),
            prove: ms(1000),
            unfold: ms(1000),
            quiet: ms(30),
            settle: ms(400),
            busy: ms(3000),
            open: ms(8000),
            borrow: ms(250),
            still: ms(700),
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

/// What came of a call.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Outcome {
    /// What the agent reads.
    pub text: String,
    /// Whether it is marked as an error: something failed or was refused, or the list ended early.
    pub failed: bool,
    /// How each step ended that was started.
    pub receipts: Vec<Receipt>,
    /// Each time the front was borrowed, for the log.
    pub borrowed: Vec<Borrowed>,
    /// The rules that let each thing through or stopped it, for the log.
    pub ruled: Vec<Ruled>,
    /// How often each rule counted that came with the call: what goes back as `dev.purepoint/used`.
    pub used: BTreeMap<String, u64>,
}

impl Outcome {
    fn error(text: impl Into<String>) -> Outcome {
        Outcome { text: text.into(), failed: true, ..Outcome::default() }
    }
}

/// What is kept about an app between calls.
#[derive(Debug, Default)]
pub(crate) struct Seat {
    pub(crate) refs: Refs,
}

/// An app's seat, and what its controls hold that it may not know of.
#[derive(Default)]
struct Chair {
    turns: Turns<(RefCell<Seat>, Doubts)>,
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
}

/// Turns look and act into work on a platform.
pub struct Engine {
    hands: Arc<dyn Hands + Send + Sync>,
    guard: Guard,
    limits: Limits,
    chairs: Mutex<HashMap<u64, Arc<Chair>>>,
    one_front: OneFront,
    stopped: AtomicBool,
    /// What the person allowed for a job, the latest job last.
    jobs: Mutex<Vec<(String, Vec<Rule>)>>,
}

/// How many jobs are remembered. Past that the one that was allowed something longest ago asks again.
const JOBS: usize = 100;

/// What was asked about isn't what would be done now.
pub(crate) const CHANGED: &str =
    "The window changed while the person was asked, so their yes was for something else.";

impl Engine {
    /// An engine for a platform.
    pub fn new(hands: Arc<dyn Hands + Send + Sync>, limits: Limits) -> Engine {
        Engine {
            hands,
            guard: Guard::default(),
            limits,
            chairs: Mutex::default(),
            one_front: OneFront::default(),
            stopped: AtomicBool::new(false),
            jobs: Mutex::default(),
        }
    }

    /// The person's stop: nothing more is done, in any app, until they resume.
    pub fn stop(&self, stopped: bool) {
        self.stopped.store(stopped, Ordering::SeqCst);
    }

    fn halted(&self, call: &Call<'_>) -> Option<&'static str> {
        if self.stopped.load(Ordering::SeqCst) {
            return Some("Stopped by the person. Don't retry until they resume.");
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
        let Some(name) = app.filter(|a| !a.trim().is_empty()) else { return self.apps(call) };
        if file.is_some_and(|f| !full_path(f)) {
            return Outcome::error("`file` has to be a full path. An address isn't one. Nothing was done.");
        }
        self.ruled(call, |table| {
            let app = self.admitted(call, table, name)?;
            let running = app.running;
            let app = if running { app } else { self.open(call, table, name, app, file)? };
            self.seated(call, app, |call, mut watch, seat| {
                // Not while another agent is at work in it.
                if let Some(file) = file.filter(|_| running) {
                    let app = watch.app.clone();
                    watch.app = self.open(call, table, name, app, Some(file)).map_err(failed)?;
                }
                let seen = watch.read(Scope::Whole)?;
                let mut told = Told::of(&seen, &watch.app, table);
                if let Some(page) = told.asks_for(filter) {
                    self.enter(call, table, &watch.app, &page).map_err(failed)?;
                    // It can have gone to another website in the meantime.
                    told = Told::of(&watch.read(Scope::Whole)?, &watch.app, table);
                }
                let mut seat = seat.borrow_mut();
                seat.refs.learn(&told);
                let text = report::look(&watch.app.name, &told, &seat.refs.lines(&told), filter);
                Ok(Outcome { text, ..Outcome::default() })
            })
        })
    }

    /// Does something by the rules that hold for this call, and keeps what was allowed for the whole job.
    fn ruled(&self, call: &Call<'_>, work: impl FnOnce(&mut Table) -> Result<Outcome, String>) -> Outcome {
        let jobs = || self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        let job = call.caller.job.as_ref();
        let before =
            job.and_then(|job| jobs().iter().find(|(j, _)| j == job).map(|(_, rules)| rules.clone()));
        let hands = Arc::clone(&self.hands);
        let mut table = Table::new(call.caller.clone(), before.unwrap_or_default()).by(move || hands.date());
        let outcome = work(&mut table).unwrap_or_else(Outcome::error);
        if let Some(job) = job.filter(|_| !table.for_job().is_empty()) {
            let mut jobs = jobs();
            let at = jobs.iter().position(|(j, _)| j == job);
            let mut rules = at.map_or_else(Vec::new, |at| jobs.remove(at).1);
            rules.extend_from_slice(table.for_job());
            jobs.push((job.clone(), rules));
            let over = jobs.len().saturating_sub(JOBS);
            jobs.drain(..over);
        }
        Outcome { used: table.used(), ruled: table.log, ..outcome }
    }

    /// Whether the agent may be in this app, or on this page of it. Asks the person if a rule says to.
    fn enter(&self, call: &Call<'_>, table: &mut Table, app: &App, place: &Place) -> Result<(), String> {
        match self.guard.enters(table, app, place) {
            Ok(by) => table.note(0, &by, true),
            Err(Verdict::Ask(question)) => {
                let what = question.what.clone();
                let yes = self.guard.ask(call.person, question, &|| self.halted(call).is_some());
                if let Some(why) = self.halted(call) {
                    return Err(why.to_owned());
                }
                table.hear(&yes.map_err(|no| format!("This was asked: {what}. {no}"))?);
            }
            Err(Verdict::Never(no)) => {
                table.note(0, &no.by, false);
                return Err(no.why);
            }
            Err(Verdict::Go(_)) => {}
        }
        Ok(())
    }

    /// Does steps in an app, and answers with a receipt for each and the window as it is then.
    pub fn act(&self, call: &Call<'_>, app: &str, steps: &Value) -> Outcome {
        self.ruled(call, |table| {
            let steps = step::parse(steps)?;
            let found = self.admitted(call, table, app)?;
            if !found.running {
                return Err(format!("{} isn't running; `look` opens it.", shown(app)));
            }
            self.seated(call, found, |call, watch, seat| {
                let mut run = Run::new(watch, seat, call, &self.guard, table, &self.one_front)?;
                let first = run.told.clone();
                let receipts = run.all(&steps);
                let was = run.before_last.clone().unwrap_or_else(|| first.clone());
                // Cancelled or gone: what was last seen has to do.
                let _ = run.settle(&was).and_then(|()| run.look(Scope::Whole));
                let text = report::act(&run, &steps, &receipts, &first);
                // Also when what was done last only couldn't be seen: the rest was asked for, and isn't done.
                let early = receipts.len() < steps.len();
                let failed =
                    early || receipts.iter().any(|r| matches!(r, Receipt::Failed(_) | Receipt::Refused(_)));
                let borrowed = run.watch.borrowed.take();
                Ok(Outcome { text, failed, receipts, borrowed, ..Outcome::default() })
            })
        })
    }

    fn apps(&self, call: &Call<'_>) -> Outcome {
        if let Some(why) = self.halted(call) {
            return Outcome::error(why);
        }
        if Table::new(call.caller.clone(), Vec::new()).is_off() {
            return Outcome::error(OFF);
        }
        let front = self.hands.person().front.app;
        let all = self.hands.apps();
        let mut lines: Vec<String> = Vec::new();
        for app in &all {
            let mut line = format!("{}\t{}", one_line(&app.name), one_line(&app.key));
            if all.iter().any(|a| a.run != app.run && a.name == app.name) {
                line += &format!("\tone of several: use {} as the app", app.run);
            }
            if matches!(app.kind, Kind::OffLimits | Kind::Unknown) {
                line += "\toff limits";
            }
            if front == Some(app.run) {
                line += "\tin front";
            }
            lines.push(harmless(&line));
        }
        lines.sort();
        Outcome { text: clip(&lines.join("\n"), 15_000), ..Outcome::default() }
    }

    /// The app a name means, if this agent may use it.
    fn admitted(&self, call: &Call<'_>, table: &mut Table, name: &str) -> Result<App, String> {
        if let Some(why) = self.halted(call) {
            return Err(why.to_owned());
        }
        let app = self.hands.find(name).ok_or_else(|| format!("There is no app called {}.", shown(name)))?;
        self.enter(call, table, &app, &Place::App)?;
        Ok(app)
    }

    /// Starts an app, or opens a file in it, and waits for the window.
    fn open(
        &self,
        call: &Call<'_>,
        table: &mut Table,
        name: &str,
        app: App,
        file: Option<&str>,
    ) -> Result<App, String> {
        let halt = || self.halted(call);
        let doubts = Doubts::default();
        let nothing = View::default();
        let action = Action::Start(file.map(str::to_owned));
        let case = |app: &App| Case {
            app: app.clone(),
            action: action.clone(),
            view: &nothing,
            marked: false,
            now: self.hands.now(),
        };
        let permit = match self.guard.judge(table, case(&app), None) {
            Verdict::Go(permit) => permit,
            Verdict::Never(no) => {
                table.note(0, &no.by, false);
                return Err(no.why);
            }
            Verdict::Ask(question) => {
                let yes = self.guard.ask(call.person, question, &|| halt().is_some());
                // It may be another app by now, or gone.
                let now = self.admitted(call, table, name)?;
                match self.guard.judge(table, case(&now), Some(&yes?)) {
                    Verdict::Go(permit) if now.key == app.key => permit,
                    _ => return Err(CHANGED.to_owned()),
                }
            }
        };
        let app = permit.app().clone();
        table.note(0, permit.by(), true);
        let mut watch = Watch::new(&*self.hands, app, &self.limits, &halt, &doubts);
        watch.start(permit).map_err(words)?;
        let end = watch.now() + self.limits.open;
        loop {
            // Not every app says which file a window shows, so that is waited for and then done without.
            let late = watch.now() >= end;
            if let Some(app) = self.hands.find(name).filter(|a| a.running) {
                self.enter(call, table, &app, &Place::App)?;
                watch.app = app;
                if let Ok(view) = watch.read(Scope::Visible) {
                    let there = !view.controls.is_empty();
                    let shows = file.is_none_or(|f| view.files.iter().any(|o| o.path == f));
                    if there && (shows || late) {
                        return Ok(watch.app);
                    }
                }
            }
            if late {
                return Err("It was opened, and has no window yet. Look again in a moment.".to_owned());
            }
            watch.pause(end).map_err(|why| format!("It was opened, but not seen: {}", words(why)))?;
        }
    }

    /// Runs `work` as the only one using the app.
    fn seated<T>(
        &self,
        call: &Call<'_>,
        app: App,
        work: impl FnOnce(&Call<'_>, Watch<'_>, &RefCell<Seat>) -> Result<T, Receipt>,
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
        let Some((seat, doubts)) = taken.it() else {
            return Err("thirdhand lost its place. Try again.".to_owned());
        };
        let person = Asking { person: call.person, note: &chair.asking };
        let call = Call { caller: call.caller.clone(), person: &person, cancelled: call.cancelled };
        work(&call, Watch::new(&*self.hands, app, &self.limits, &halt, doubts), seat).map_err(words)
    }
}

/// `/a/b.txt`, or `C:\\a\\b.txt`.
fn full_path(file: &str) -> bool {
    let drive = file.as_bytes().get(1..3).is_some_and(|b| b[0] == b':' && (b[1] == b'\\' || b[1] == b'/'));
    file.starts_with(['/', '\\']) || drive
}

fn words(receipt: Receipt) -> String {
    match receipt {
        Receipt::Refused(r) | Receipt::Failed(r) | Receipt::Sent(r) => r.words,
        Receipt::Confirmed(_) => String::new(),
    }
}
