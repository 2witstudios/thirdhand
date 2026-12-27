//! One list of steps in one app: what every step goes through, whatever it does.
//!
//! find → judge → do → see. `steps` says what each kind of step does on that way.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::asking::places;
use crate::engine::{CHANGED, Going};
use crate::filled::{Filled, holds};
use crate::find::Refs;
use crate::front::{Back, OneFront};
use crate::guard::{Case, Guard, No, Permit, Question, Verdict, Yes};
use crate::hands::{Action, Moment, Scope};
use crate::place::{Place, Site};
use crate::receipt::{self, Evidence, Reason, Receipt, failed};
use crate::step::Step;
use crate::table::Table;
use crate::text::same_text;
use crate::told::Told;
use crate::view::{Control, Id, Tick, View};
use crate::watch::{Acted, Seen, Undone, Watch};

/// A control a step set, as the step left it.
pub(crate) struct Left {
    pub(crate) step: usize,
    pub(crate) id: Id,
    pub(crate) line: String,
    value: (String, Option<Tick>),
}

/// The state of a list being carried out.
pub(crate) struct Run<'a> {
    pub(crate) watch: Watch<'a>,
    pub(crate) refs: &'a RefCell<Refs>,
    pub(crate) call: &'a Going<'a>,
    /// What may be done, with what the person has said during this call.
    pub(crate) table: &'a mut Table,
    pub(crate) guard: &'a Guard,
    pub(crate) one_front: &'a OneFront,
    /// The window as last read, by which everything is judged.
    pub(crate) seen: Seen,
    /// What the agent may hear of it. Whatever it reads comes from here.
    pub(crate) told: Told,
    /// The step being done, counted from 1.
    pub(crate) at: usize,
    pub(crate) marked: bool,
    /// The websites the step is done on, once that was judged.
    pub(crate) on: Option<Vec<Site>>,
    pub(crate) filled: Vec<Filled>,
    /// The steps after which the system didn't say that the front was back.
    pub(crate) kept_front: HashMap<usize, Back>,
    pub(crate) left: Vec<Left>,
    /// The control whose options are showing because of us.
    pub(crate) unfolded: Option<Control>,
    /// Since a `front` step, until a `wait`.
    pub(crate) stays_in_front: bool,
    /// The window before the last step that did something, so a `wait` knows what is new.
    pub(crate) before_last: Option<Told>,
    /// What the app said on the way, with the step it came after.
    pub(crate) said: Vec<(usize, String)>,
    /// Options that were showing and are closed again.
    pub(crate) offered: Vec<(usize, String)>,
}

impl<'a> Run<'a> {
    pub(crate) fn new(
        mut watch: Watch<'a>,
        refs: &'a RefCell<Refs>,
        call: &'a Going<'a>,
        guard: &'a Guard,
        table: &'a mut Table,
        one_front: &'a OneFront,
    ) -> Result<Run<'a>, Receipt> {
        let seen = watch.read(Scope::Whole)?;
        let told = Told::of(&seen, &watch.app, table);
        table.read(&told);
        refs.borrow_mut().learn(&told, &seen);
        Ok(Run {
            watch,
            refs,
            call,
            table,
            guard,
            one_front,
            seen,
            told,
            at: 0,
            marked: false,
            on: None,
            filled: Vec::new(),
            kept_front: HashMap::new(),
            left: Vec::new(),
            unfolded: None,
            stays_in_front: false,
            before_last: None,
            said: Vec::new(),
            offered: Vec::new(),
        })
    }

    /// Does the steps until one stops the list. There is a receipt for each that was started.
    pub(crate) fn all(&mut self, steps: &[Step]) -> Vec<Receipt> {
        let mut receipts: Vec<Receipt> = Vec::new();
        for (i, step) in steps.iter().enumerate() {
            (self.at, self.marked, self.on) = (i + 1, step.risky, None);
            self.table.step = self.at;
            let (was, heard) = (self.seen.clone(), self.told.clone());
            let receipt = self.step(step).unwrap_or_else(|r| r);
            let over = receipt.stops();
            receipts.push(receipt);
            self.note(&heard);
            if over {
                break;
            }
            // Before filling in what may be a new page or a cleared form, let the app finish.
            if steps.get(i + 1).is_some_and(Step::fills) && !step.fills() && self.settle(&was).is_err() {
                continue;
            }
        }
        let _ = self.let_go();
        receipts
    }

    /// Reads the window again.
    pub(crate) fn look(&mut self, scope: Scope) -> Result<(), Receipt> {
        self.seen = self.watch.read(scope)?;
        self.tell();
        Ok(())
    }

    /// What the agent may hear of the window, by what is allowed now.
    fn tell(&mut self) {
        self.told = Told::of(&self.seen, &self.watch.app, self.table);
        self.table.read(&self.told);
        self.refs.borrow_mut().learn(&self.told, &self.seen);
    }

    /// The control a step means. The one before may still be bringing it up.
    pub(crate) fn find(&mut self, target: &str) -> Result<Control, Receipt> {
        let end = self.watch.now() + self.watch.limits.appear;
        loop {
            self.look(Scope::Visible)?;
            let found = self.refs.borrow().find(target, &self.told).map(|c| c.id);
            // What the agent knows of it can be less than there is.
            let found = found.map(|id| self.seen.get(id).cloned().unwrap_or_default());
            match found {
                // It may be on the page of a website that nobody has been asked about.
                Err(_) if self.enter()? => {}
                Err(m) if m.may_come && self.watch.now() < end => drop(self.watch.pause(end)?),
                found => return found.map_err(Receipt::from),
            }
        }
    }

    /// Leave to do what `make` comes to, which is asked again whenever time has passed: first for being where it is
    /// done, then for the step.
    fn permit(&mut self, make: &Make<'_, 'a>) -> Result<Permit, Receipt> {
        let mut yes: Option<Yes> = None;
        loop {
            let action = self.ready(make)?;
            let question = match self.judge(action, yes.as_ref()) {
                Verdict::Go(permit) => return Ok(permit),
                Verdict::Never(no) => return Err(self.refused(no)),
                Verdict::Ask(_) if yes.is_some_and(|y| !y.is_for_all_steps()) => return Err(failed(CHANGED)),
                Verdict::Ask(question) => question,
            };
            // An open list would have the person's keys for as long as they think.
            let unfolded = self.unfolded.clone();
            self.fold()?;
            yes = Some(self.ask(question)?);
            // People take their time, and windows change.
            self.look(Scope::Visible)?;
            if let Some(of) = unfolded {
                self.unfold(&of)?;
                self.unfolded = Some(of);
            }
        }
    }

    /// The action, as long as it is where the step was to be done. What was meant for one website is never done
    /// on another, whoever would allow it there.
    pub(crate) fn make(&mut self, make: &Make<'_, 'a>) -> Result<Action, Receipt> {
        let action = make(self)?;
        let places = places(&self.watch.app, &action, &self.seen);
        let now: Vec<Site> = places.iter().flat_map(Place::sites).cloned().collect();
        let first = self.on.get_or_insert_with(|| now.clone());
        if now.iter().any(|site| !first.contains(site)) {
            return Err(failed("The page went to another website meanwhile, so this wasn't done."));
        }
        Ok(action)
    }

    /// Asks the person, and goes by what they said for the rest of the call.
    pub(crate) fn ask(&mut self, question: Box<Question>) -> Result<Yes, Receipt> {
        // The question says all there is to say, which can be more than the agent may hear.
        let what = if self.told.whole { question.what.as_str() } else { "do this" };
        let seen = vec![format!("asked to {what}")];
        let yes = self.guard.ask(self.call.person, self.table, question, &|| self.watch.check().is_err());
        self.watch.check()?;
        let yes = yes.map_err(|no| Receipt::Refused(Reason::new(no).seeing(seen)))?;
        Ok(yes)
    }

    /// A rule says no.
    pub(crate) fn refused(&mut self, no: No) -> Receipt {
        self.table.note(self.at, &no.by, false);
        Receipt::Refused(Reason::new(no.why))
    }

    /// Asks for the website of the page in the window, if that is one to ask for. Whether it can be read now.
    pub(crate) fn enter(&mut self) -> Result<bool, Receipt> {
        let page = self.told.withheld.iter().find(|w| w.place.pages().len() == 1);
        let Some(page) = page.map(|w| w.place.clone()) else { return Ok(false) };
        match self.guard.enters(self.table, &self.watch.app, &page) {
            Ok(_) => {}
            Err(Verdict::Ask(question)) => drop(self.ask(question)?),
            Err(Verdict::Never(no)) => return Err(self.refused(no)),
            Err(Verdict::Go(_)) => return Ok(false),
        }
        self.look(Scope::Visible)?;
        Ok(true)
    }

    pub(crate) fn judge(&self, action: Action, yes: Option<&Yes>) -> Verdict {
        let case = Case {
            app: self.watch.app.clone(),
            view: &self.seen,
            // The agent's "risky" is about what is done there, and not about coming forward for it.
            marked: self.marked && !matches!(action, Action::Front),
            stood: self.refs.borrow().stood(action.control()),
            now: self.watch.now(),
            action,
        };
        self.guard.judge(self.table, case, yes)
    }

    /// Gets leave and does it, in front if it has to be.
    pub(crate) fn carry_out(&mut self, make: &Make<'_, 'a>) -> Result<Acted, Receipt> {
        let mut tries = 0;
        loop {
            tries += 1;
            let permit = self.permit(make)?;
            self.refs.borrow_mut().acts();
            let noted = self.table.noted();
            self.table.note(self.at, permit.by(), true);
            let undone = if self.stays_in_front {
                Undone::NeedsFront(permit)
            } else {
                match self.watch.act(permit, &self.seen) {
                    Ok(acted) => return Ok(acted),
                    Err(undone) => undone,
                }
            };
            self.table.take_back(noted);
            let undone = match undone {
                Undone::NeedsFront(permit) => match self.in_front(permit, make) {
                    Ok(acted) => return Ok(acted),
                    Err(undone) => undone,
                },
                undone => undone,
            };
            match undone {
                Undone::Over(receipt) => return Err(receipt),
                // It isn't what was judged: judge what it is now.
                _ if tries < 3 => self.look(Scope::Visible)?,
                _ => return Err(failed("It keeps changing, so it wasn't used.")),
            }
        }
    }

    /// Does it, and looks until something proves it or nothing will.
    pub(crate) fn do_and_see(&mut self, make: &Make<'_, 'a>) -> Result<Receipt, Receipt> {
        let acted = self.carry_out(make)?;
        self.before_last = Some(Told::of(&acted.before, &self.watch.app, self.table));
        let receipt = self.see(&acted);
        self.remember(&acted, &receipt);
        Ok(receipt)
    }

    pub(crate) fn see(&mut self, acted: &Acted) -> Receipt {
        let end = acted.done + self.watch.limits.prove;
        // Whether anything changed is told of what the agent may see, and of nothing else.
        let before = Told::of(&acted.before, &self.watch.app, self.table);
        loop {
            // It is done: whatever goes wrong now, it can't be called undone.
            if let Err(Receipt::Failed(why)) = self.look(Scope::Visible) {
                let words = format!("It was done, but not seen: {}", why.words);
                return Receipt::Sent(Reason::new(words).done().stopping());
            }
            let changed = !self.told.same(&before);
            if let Some(evidence) = Evidence::find(acted, &self.seen, &self.watch.heard, changed) {
                return Receipt::Confirmed(evidence);
            }
            let hope = receipt::may_come(acted, &self.seen, &self.watch.heard);
            // With no hope of proof, still see what comes of it.
            let answered = !hope && changed;
            if answered || self.watch.now() >= end {
                return receipt::unconfirmed(acted, &self.seen, &self.watch.heard, changed);
            }
            if let Err(Receipt::Failed(why)) = self.watch.pause(end) {
                let words = format!("It was done, but not seen: {}", why.words);
                return Receipt::Sent(Reason::new(words).done().stopping());
            }
        }
    }

    /// Keeps what a step set, to be read again before it could be sent off, and shown at the end.
    fn remember(&mut self, acted: &Acted, receipt: &Receipt) {
        if acted.action.commits() {
            // What the app did to its fields just now is its answer.
            let seen = &self.seen;
            self.filled.retain_mut(|f| {
                f.sent_off = true;
                holds(&f.action, seen) == Some(true)
            });
        }
        let control = |view: &View| acted.action.control().and_then(|c| view.get(c.id)).cloned();
        let (Some(control), Some(told)) = (control(&self.seen), control(&self.told)) else { return };
        let fills = matches!(acted.action, Action::Write(..) | Action::Set(..) | Action::Pick { .. });
        if fills && !acted.action.commits() {
            self.filled.retain(|f| f.action.control().map(|c| c.id) != Some(control.id));
            if !matches!(receipt, Receipt::Failed(_)) {
                self.filled.push(Filled { step: self.at, action: acted.action.clone(), sent_off: false });
            }
        }
        if fills || control.tick.is_some() {
            self.left.retain(|l| l.id != control.id);
            let value = (control.value.clone(), control.tick);
            self.left.push(Left {
                step: self.at,
                id: control.id,
                line: self.refs.borrow().line(&told),
                value,
            });
        }
    }

    /// Notes what the app said since, which can be gone again by the end.
    fn note(&mut self, was: &View) {
        let old: HashSet<&str> = was.texts().collect();
        let new = self.told.texts().filter(|t| !old.contains(t) && !t.ends_with('…'));
        self.said.extend(new.map(|t| (self.at, t.to_owned())));
    }

    /// Waits until the window has stopped changing, and doesn't say it is busy.
    pub(crate) fn settle(&mut self, was: &View) -> Result<(), Receipt> {
        let began: Moment = self.watch.now();
        let (calm, busy) = (began + self.watch.limits.settle, began + self.watch.limits.busy);
        loop {
            let last = self.seen.clone();
            let quiet = self.watch.now() + self.watch.limits.quiet;
            let something = self.watch.pause(quiet)?;
            self.look(Scope::Visible)?;
            let old: HashSet<&str> = was.texts().collect();
            // "Loading…": the app says it isn't done, or its browser does.
            let loading = self.told.loading && !was.loading
                || self.told.texts().any(|t| t.ends_with('…') && !old.contains(t));
            let now = self.watch.now();
            if !loading && (now >= calm || !something && self.seen.same(&last)) || now >= busy {
                return Ok(());
            }
        }
    }

    /// What a step set that shows something else by now, though no later step touched it.
    pub(crate) fn changed_since(&self, step: usize) -> bool {
        let left = self.left.iter().find(|l| l.step == step);
        left.is_some_and(|l| {
            self.seen.get(l.id).is_some_and(|c| c.tick != l.value.1 || !same_text(&c.value, &l.value.0))
        })
    }
}

/// How a step comes to its action, from the window as it is at that moment.
pub(crate) type Make<'m, 'a> = dyn Fn(&mut Run<'a>) -> Result<Action, Receipt> + 'm;
