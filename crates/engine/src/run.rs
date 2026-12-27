//! One list of steps in one app: what every step goes through, whatever it does.
//!
//! find → judge → do → see. `steps` says what each kind of step does on that way.

use std::cell::RefCell;
use std::collections::HashSet;

use crate::engine::{CHANGED, Call, Seat};
use crate::front::OneFront;
use crate::guard::{Caller, Case, Guard, Permit, Trust, Verdict};
use crate::hands::{Action, Moment, Scope};
use crate::receipt::{self, Evidence, Reason, Receipt, failed};
use crate::step::Step;
use crate::text::{same_but_for_spacing, same_text};
use crate::view::{Control, Id, Tick, View};
use crate::watch::{Acted, Seen, Undone, Watch};

/// A field a step filled in, and what it held then.
#[derive(Clone)]
pub(crate) struct Filled {
    step: usize,
    action: Action,
    /// Held its text after a step that may have sent it off. Whatever is there later may be a new form.
    sent_off: bool,
}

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
    pub(crate) seat: &'a RefCell<Seat>,
    pub(crate) call: &'a Call<'a>,
    /// Who asks, with what the person has said during this call.
    pub(crate) caller: Caller,
    pub(crate) guard: &'a Guard,
    pub(crate) one_front: &'a OneFront,
    /// The window as last read.
    pub(crate) seen: Seen,
    /// The step being done, counted from 1.
    pub(crate) at: usize,
    pub(crate) marked: bool,
    /// When each step began.
    pub(crate) began: Vec<Moment>,
    pub(crate) filled: Vec<Filled>,
    /// The steps after which the front couldn't be given back.
    pub(crate) kept_front: HashSet<usize>,
    pub(crate) left: Vec<Left>,
    /// The control whose options are showing because of us.
    pub(crate) unfolded: Option<Control>,
    /// Since a `front` step, until a `wait`.
    pub(crate) stays_in_front: bool,
    /// The window before the last step that did something, so a `wait` knows what is new.
    pub(crate) before_last: Option<Seen>,
    /// What the app said on the way, with the step it came after.
    pub(crate) said: Vec<(usize, String)>,
    /// Options that were showing and are closed again.
    pub(crate) offered: Vec<(usize, String)>,
}

impl<'a> Run<'a> {
    pub(crate) fn new(
        watch: Watch<'a>,
        seat: &'a RefCell<Seat>,
        call: &'a Call<'a>,
        guard: &'a Guard,
        one_front: &'a OneFront,
    ) -> Result<Run<'a>, Receipt> {
        let seen = watch.read(Scope::Whole)?;
        seat.borrow_mut().refs.learn(&seen);
        Ok(Run {
            watch,
            seat,
            call,
            caller: call.caller.clone(),
            guard,
            one_front,
            seen,
            at: 0,
            marked: false,
            began: Vec::new(),
            filled: Vec::new(),
            kept_front: HashSet::new(),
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
            (self.at, self.marked) = (i + 1, step.risky);
            self.began.push(self.watch.now());
            let was = self.seen.clone();
            let receipt = self.step(step).unwrap_or_else(|r| r);
            let over = receipt.stops();
            receipts.push(receipt);
            self.note(&was);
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
        self.seat.borrow_mut().refs.learn(&self.seen);
        Ok(())
    }

    /// The control a step means. The one before may still be bringing it up.
    pub(crate) fn find(&mut self, target: &str) -> Result<Control, Receipt> {
        let end = self.watch.now() + self.watch.limits.appear;
        loop {
            self.look(Scope::Visible)?;
            let found = self.seat.borrow().refs.find(target, &self.seen).cloned();
            match found {
                Err(m) if m.may_come && self.watch.now() < end => drop(self.watch.pause(end)?),
                found => return found.map_err(Receipt::from),
            }
        }
    }

    /// Leave to do what `make` comes to, which is asked again whenever time has passed.
    fn permit(&mut self, make: &Make<'_, 'a>) -> Result<Permit, Receipt> {
        let action = self.ready(make)?;
        let question = match self.judge(action, None) {
            Verdict::Go(permit) => return Ok(permit),
            Verdict::Never(why) => return Err(Receipt::Refused(Reason::new(why))),
            Verdict::Ask(question) => question,
        };
        let seen = vec![format!("asked about {}", question.what)];
        // An open list would have the person's keys for as long as they think.
        let unfolded = self.unfolded.clone();
        self.fold()?;
        let yes = self.guard.ask(self.call.person, question, &|| self.watch.check().is_err());
        self.watch.check()?;
        let yes = yes.map_err(|no| Receipt::Refused(Reason::new(no).seeing(seen)))?;
        self.caller.habits.extend(yes.habit().cloned());
        // People take their time, and windows change.
        self.look(Scope::Visible)?;
        if let Some(of) = unfolded {
            self.unfold(&of)?;
            self.unfolded = Some(of);
        }
        let action = self.ready(make)?;
        match self.judge(action, Some(&yes)) {
            Verdict::Go(permit) => Ok(permit),
            _ => Err(failed(CHANGED)),
        }
    }

    /// The action, with every field checked if it could send them off.
    fn ready(&mut self, make: &Make<'_, 'a>) -> Result<Action, Receipt> {
        let action = make(self)?;
        if !action.commits() || self.filled.is_empty() {
            return Ok(action);
        }
        // Coming to the action reads the window once more, and what was just checked may have changed.
        for _ in 0..3 {
            self.recheck()?;
            let action = make(self)?;
            if self.still_filled() {
                return Ok(action);
            }
        }
        Err(failed("What was filled in keeps changing, so this wasn't done."))
    }

    pub(crate) fn judge(&self, action: Action, yes: Option<&crate::guard::Yes>) -> Verdict {
        let case = Case {
            app: self.watch.app.clone(),
            action,
            view: &self.seen,
            marked: self.marked,
            now: self.watch.now(),
        };
        self.guard.judge(&self.caller, case, yes)
    }

    /// Gets leave and does it, in front if it has to be.
    pub(crate) fn carry_out(&mut self, make: &Make<'_, 'a>) -> Result<Acted, Receipt> {
        let mut tries = 0;
        loop {
            tries += 1;
            let permit = self.permit(make)?;
            let undone = if self.stays_in_front {
                Undone::NeedsFront(permit)
            } else {
                match self.watch.act(permit, &self.seen) {
                    Ok(acted) => return Ok(acted),
                    Err(undone) => undone,
                }
            };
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
        self.before_last = Some(acted.before.clone());
        let receipt = self.see(&acted);
        self.remember(&acted, &receipt);
        Ok(receipt)
    }

    fn see(&mut self, acted: &Acted) -> Receipt {
        let end = acted.done + self.watch.limits.prove;
        loop {
            // It is done: whatever goes wrong now, it can't be called undone.
            if let Err(Receipt::Failed(why)) = self.look(Scope::Visible) {
                let words = format!("It was done, but not seen: {}", why.words);
                return Receipt::Sent(Reason::new(words).done().stopping());
            }
            if let Some(evidence) = Evidence::find(acted, &self.seen, &self.watch.heard) {
                return Receipt::Confirmed(evidence);
            }
            let hope = receipt::may_come(acted, &self.seen, &self.watch.heard);
            // With no hope of proof, still see what comes of it.
            let answered = !hope && !self.seen.same(&acted.before);
            if answered || self.watch.now() >= end {
                return receipt::unconfirmed(acted, &self.seen, &self.watch.heard);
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
        let Some(control) = acted.action.control().and_then(|c| self.seen.get(c.id)).cloned() else { return };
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
                line: self.seat.borrow().refs.line(&control),
                value,
            });
        }
    }

    /// Whether every field still shows what this call put there.
    pub(crate) fn still_filled(&self) -> bool {
        still_filled(&self.filled, &self.seen)
    }

    /// Reads every field set in this call once more. One that changed is set right once.
    fn recheck(&mut self) -> Result<(), Receipt> {
        self.look(Scope::Visible)?;
        for again in [false, true] {
            let wrong = self.filled.iter().position(|f| holds(&f.action, &self.seen) == Some(false));
            let Some(first) = wrong else { return Ok(()) };
            let Filled { step, sent_off, .. } = self.filled[first];
            if again || sent_off {
                let words = format!(
                    "What step {step} filled in has changed since, so this wasn't done. Look before going on."
                );
                return Err(failed(words));
            }
            // All that changed, in the order they were filled in. Doing it again would note it as this
            // step's, or drop it if it fails, and then nobody would look whether it is right.
            let filled = self.filled.clone();
            for f in &filled[first..] {
                if holds(&f.action, &self.seen) == Some(false) {
                    self.set_right(&f.action)?;
                }
            }
            self.filled = filled;
            self.look(Scope::Visible)?;
        }
        Ok(())
    }

    fn set_right(&mut self, action: &Action) -> Result<(), Receipt> {
        let (at, marked) = (self.at, std::mem::take(&mut self.marked));
        let done = match action {
            Action::Pick { of, option } => self.pick(of, &option.label).map(drop),
            fill => self.carry_out(&|_| Ok(fill.clone())).map(|acted| drop(self.see(&acted))),
        };
        (self.at, self.marked) = (at, marked);
        done
    }

    /// Notes what the app said since, which can be gone again by the end.
    fn note(&mut self, was: &View) {
        let old: HashSet<&str> = was.texts().collect();
        let new = self.seen.texts().filter(|t| !old.contains(t) && !t.ends_with('…'));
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
            // "Loading…": the app says it isn't done.
            let loading = self.seen.texts().any(|t| t.ends_with('…') && !old.contains(t));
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

    pub(crate) fn trusted(&self) -> bool {
        self.caller.trust == Trust::Full
    }
}

/// How a step comes to its action, from the window as it is at that moment.
pub(crate) type Make<'m, 'a> = dyn Fn(&mut Run<'a>) -> Result<Action, Receipt> + 'm;

pub(crate) fn still_filled(filled: &[Filled], view: &View) -> bool {
    filled.iter().all(|f| holds(&f.action, view) != Some(false))
}

/// Whether a field still holds what it was given. Nothing if it can't be seen.
fn holds(action: &Action, view: &View) -> Option<bool> {
    let was = action.control()?;
    let now = view.get(was.id).or_else(|| {
        // A page may have drawn it anew.
        let mut alike = view.controls.iter().filter(|c| c.role == was.role && c.label == was.label);
        alike.next().filter(|_| !was.label.is_empty() && alike.next().is_none())
    })?;
    Some(match action {
        Action::Write(_, text) => same_but_for_spacing(text, &now.value),
        Action::Set(_, n) => receipt::number(&now.value).is_none_or(|v| (v - n).abs() < 1e-6),
        Action::Pick { option, .. } => now.value == option.label,
        _ => true,
    })
}
