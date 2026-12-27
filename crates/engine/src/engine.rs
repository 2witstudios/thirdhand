//! The front door: `look` and `act`, one agent at a time in each app.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

use crate::find::Refs;
use crate::guard::{Ask, Caller, Case, Guard, Question, Said, Verdict};
use crate::hands::{Action, App, Hands, Kind, Scope};
use crate::receipt::Receipt;
use crate::report;
use crate::run::Run;
use crate::step;
use crate::text::{clip, harmless, one_line};
use crate::view::View;
use crate::watch::{Borrowed, Doubts, Seen, Watch};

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
    /// Whether it is marked as an error.
    pub failed: bool,
    /// How each step ended that was started.
    pub receipts: Vec<Receipt>,
    /// Each time the front was borrowed, for the log.
    pub borrowed: Vec<Borrowed>,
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

/// An app's seat. Whoever has taken it out is the one using the app.
#[derive(Default)]
struct Chair {
    seat: Mutex<Option<(RefCell<Seat>, Doubts)>>,
    free: Condvar,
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
    one_front: Mutex<()>,
    stopped: AtomicBool,
}

/// What was asked about isn't what would be done now.
pub(crate) const CHANGED: &str =
    "The window changed while the person was asked, so their yes was for something else.";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    /// An engine for a platform.
    pub fn new(hands: Arc<dyn Hands + Send + Sync>, limits: Limits) -> Engine {
        Engine {
            hands,
            guard: Guard::default(),
            limits,
            chairs: Mutex::default(),
            one_front: Mutex::default(),
            stopped: AtomicBool::new(false),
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
        let result = self.admitted(call, name).and_then(|app| {
            let app = if app.running && file.is_none() { app } else { self.open(call, name, app, file)? };
            self.seated(call, app, |_, watch, seat| {
                let view = watch.read(Scope::Whole)?;
                let mut seat = seat.borrow_mut();
                seat.refs.learn(&view);
                let text = report::look(&watch.app.name, &view, &seat.refs.lines(&view), filter);
                Ok(Outcome { text, ..Outcome::default() })
            })
        });
        result.unwrap_or_else(Outcome::error)
    }

    /// Does steps in an app, and answers with a receipt for each and the window as it is then.
    pub fn act(&self, call: &Call<'_>, app: &str, steps: &Value) -> Outcome {
        let result = step::parse(steps).and_then(|steps| {
            let found = self.admitted(call, app)?;
            if !found.running {
                return Err(format!("{} isn't running; `look` opens it.", shown(app)));
            }
            self.seated(call, found, |call, watch, seat| {
                let mut run = Run::new(watch, seat, call, &self.guard, &self.one_front)?;
                let first: Seen = run.seen.clone();
                let receipts = run.all(&steps);
                let was = run.before_last.clone().unwrap_or_else(|| first.clone());
                // Cancelled or gone: what was last seen has to do.
                let _ = run.settle(&was).and_then(|()| run.look(Scope::Whole));
                let text = report::act(&run, &steps, &receipts, &first);
                let failed = receipts.iter().any(|r| matches!(r, Receipt::Failed(_) | Receipt::Refused(_)));
                let borrowed = run.watch.borrowed.take();
                Ok(Outcome { text, failed, receipts, borrowed })
            })
        });
        result.unwrap_or_else(Outcome::error)
    }

    fn apps(&self, call: &Call<'_>) -> Outcome {
        if let Some(why) = self.halted(call) {
            return Outcome::error(why);
        }
        let front = self.hands.person().front;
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
    fn admitted(&self, call: &Call<'_>, name: &str) -> Result<App, String> {
        if let Some(why) = self.halted(call) {
            return Err(why.to_owned());
        }
        let app = self.hands.find(name).ok_or_else(|| format!("There is no app called {}.", shown(name)))?;
        self.guard.admits(&call.caller, &app)?;
        Ok(app)
    }

    /// Starts an app, or opens a file in it, and waits for the window.
    fn open(&self, call: &Call<'_>, name: &str, app: App, file: Option<&str>) -> Result<App, String> {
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
        let permit = match self.guard.judge(&call.caller, case(&app), None) {
            Verdict::Go(permit) => permit,
            Verdict::Never(why) => return Err(why),
            Verdict::Ask(question) => {
                let yes = self.guard.ask(call.person, question, &|| halt().is_some());
                // It may be another app by now, or gone.
                let now = self.admitted(call, name)?;
                match self.guard.judge(&call.caller, case(&now), Some(&yes?)) {
                    Verdict::Go(permit) if now.key == app.key => permit,
                    _ => return Err(CHANGED.to_owned()),
                }
            }
        };
        let mut watch = Watch::new(&*self.hands, app, &self.limits, &halt, &doubts);
        watch.start(permit).map_err(words)?;
        let end = watch.now() + self.limits.open;
        loop {
            // Not every app says which file a window shows, so that is waited for and then done without.
            let late = watch.now() >= end;
            if let Some(app) = self.hands.find(name).filter(|a| a.running) {
                self.guard.admits(&call.caller, &app)?;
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
            watch.pause(end).map_err(words)?;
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
            let mut chairs = lock(&self.chairs);
            if chairs.len() > 50 {
                let running: Vec<u64> = self.hands.apps().iter().map(|a| a.run).collect();
                chairs.retain(|run, _| running.contains(run));
            }
            let seat = || Mutex::new(Some(Default::default()));
            let new = || Arc::new(Chair { seat: seat(), ..Chair::default() });
            Arc::clone(chairs.entry(app.run).or_insert_with(new))
        };
        let taken = self.sit(call, &chair, &app)?;
        let halt = || self.halted(call);
        let Some((seat, doubts)) = &taken.seat else {
            return Err("thirdhand lost its place. Try again.".to_owned());
        };
        let person = Asking { person: call.person, note: &chair.asking };
        let call = Call { caller: call.caller.clone(), person: &person, cancelled: call.cancelled };
        work(&call, Watch::new(&*self.hands, app, &self.limits, &halt, doubts), seat).map_err(words)
    }

    fn sit<'c>(&self, call: &Call<'_>, chair: &'c Chair, app: &App) -> Result<Taken<'c>, String> {
        let slice = Duration::from_millis(50);
        let mut waited = Duration::ZERO;
        let mut seat = lock(&chair.seat);
        loop {
            if let Some(taken) = seat.take() {
                return Ok(Taken { chair, seat: Some(taken) });
            }
            if let Some(why) = self.halted(call) {
                return Err(why.to_owned());
            }
            if waited >= self.limits.turn {
                let app = shown(&app.name);
                return Err(if chair.asking.load(Ordering::SeqCst) {
                    format!(
                        "Another agent is using {app}, and waits for the person to answer a question, which can take minutes. Try again later."
                    )
                } else {
                    format!("Another agent is using {app}. Try again when it is done.")
                });
            }
            let (back, late) = chair.free.wait_timeout(seat, slice).unwrap_or_else(PoisonError::into_inner);
            seat = back;
            if late.timed_out() {
                waited += slice;
            }
        }
    }
}

/// The seat, while someone has it. It goes back however the work ends.
struct Taken<'c> {
    chair: &'c Chair,
    seat: Option<(RefCell<Seat>, Doubts)>,
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        self.chair.asking.store(false, Ordering::SeqCst);
        *lock(&self.chair.seat) = self.seat.take();
        self.chair.free.notify_one();
    }
}

fn words(receipt: Receipt) -> String {
    match receipt {
        Receipt::Refused(r) | Receipt::Failed(r) | Receipt::Sent(r) => r.words,
        Receipt::Confirmed(_) => String::new(),
    }
}

fn shown(name: &str) -> String {
    harmless(&clip(&one_line(name), 60))
}
