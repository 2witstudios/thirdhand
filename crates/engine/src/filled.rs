//! What a call has filled in, read again before anything could send it off.

use crate::deeds::turns;
use crate::draft::along;
use crate::hands::{Action, Scope};
use crate::held::Held;
use crate::receipt::{self, Receipt, failed};
use crate::run::{Make, Run};
use crate::text::{same_but_for_spacing, same_text};
use crate::view::{Control, Role, View};
use crate::watch::Acted;

/// What a step filled in, chose or ticked.
#[derive(Clone)]
pub(crate) struct Filled {
    pub(crate) step: usize,
    action: Action,
    /// The control as the step left it, and its line.
    pub(crate) left: Control,
    pub(crate) line: String,
    stage: Stage,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// The next step that commits takes it along.
    Ready,
    /// Held its text after a step that may have sent it off. Whatever is there later may be a new form.
    Sent,
    /// It is no part of what comes after.
    Over,
}

impl<'a> Run<'a> {
    /// The action, with every field checked if it could send them off.
    pub(crate) fn ready(&mut self, make: &Make<'_, 'a>) -> Result<Action, Receipt> {
        let action = self.make(make)?;
        if !action.commits() || !self.set.iter().any(Filled::goes) {
            return Ok(action);
        }
        // Coming to the action reads the window once more, and what was just checked may have changed.
        for _ in 0..3 {
            self.recheck()?;
            let action = self.make(make)?;
            if still_filled(&self.set, &self.seen) {
                return Ok(action);
            }
        }
        Err(failed("What was filled in keeps changing, so this wasn't done."))
    }

    /// Reads every field set in this call once more. One that changed is set right once.
    fn recheck(&mut self) -> Result<(), Receipt> {
        self.look(Scope::Visible)?;
        for again in [false, true] {
            let wrong = self.set.iter().position(|f| f.is_wrong(&self.seen));
            let Some(first) = wrong else { return Ok(()) };
            let Filled { step, stage, .. } = self.set[first];
            if again || stage == Stage::Sent {
                let words = format!(
                    "What step {step} filled in has changed since, so this wasn't done. Look before going on."
                );
                return Err(failed(words));
            }
            // All that changed, in the order they were filled in. Doing it again would note it as this
            // step's, or drop it if it fails, and then nobody would look whether it is right.
            let set = self.set.clone();
            for f in &set[first..] {
                if f.is_wrong(&self.seen) {
                    self.set_right(&f.action)?;
                }
            }
            self.set = set;
            self.look(Scope::Visible)?;
        }
        Ok(())
    }

    /// Fields that show something else by now are no longer ours to set right.
    pub(crate) fn leave_changed(&mut self) {
        let wrong = self.set.iter_mut().filter(|f| f.is_wrong(&self.seen));
        wrong.for_each(|f| f.stage = Stage::Over);
    }

    /// Keeps what a step set, to be read again before it could be sent off, and shown at the end.
    pub(crate) fn remember(&mut self, acted: &Acted, receipt: &Receipt) {
        let commits = acted.action.commits();
        if commits {
            // Behind another tab, or on a page before this, it is still there. What else the app did to its fields just now is its answer.
            let tab = acted.action.control().is_some_and(|c| c.role == Role::Tab || turns(&c.label));
            for f in self.set.iter_mut().filter(|f| f.goes()) {
                let there = holds(&f.action, &self.seen).unwrap_or(tab);
                f.stage = if there { Stage::Sent } else { Stage::Over };
            }
        }
        let control = |view: &View| acted.action.control().and_then(|c| view.get(c.id)).cloned();
        let (Some(left), Some(told)) = (control(&self.seen), control(&self.told)) else { return };
        let fills = matches!(acted.action, Action::Write(..) | Action::Set(..) | Action::Pick { .. });
        if fills || left.tick.is_some() {
            let over = commits || matches!(receipt, Receipt::Failed(_));
            self.set.retain(|f| f.left.id != left.id);
            self.set.push(Filled {
                step: self.at,
                action: acted.action.clone(),
                left,
                line: self.refs.borrow().line(&told),
                stage: if over { Stage::Over } else { Stage::Ready },
            });
        }
    }

    /// What a step set that shows something else by now, though no later step touched it.
    pub(crate) fn changed_since(&self, step: usize) -> bool {
        self.set.iter().find(|f| f.step == step).is_some_and(|f| {
            let now = self.seen.get(f.left.id);
            now.is_some_and(|c| c.tick != f.left.tick || !same_text(&c.value, &f.left.value))
        })
    }

    fn set_right(&mut self, action: &Action) -> Result<(), Receipt> {
        let (at, marked, on) = (self.at, std::mem::take(&mut self.marked), self.on.take());
        let done = match action {
            Action::Pick { of, option } => self.pick(of, &option.label).map(drop),
            fill => self.carry_out(&|_| Ok(fill.clone())).map(|acted| drop(self.see(&acted))),
        };
        (self.at, self.marked, self.on) = (at, marked, on);
        done
    }
}

impl Filled {
    /// Whether it may still be sent off.
    fn goes(&self) -> bool {
        self.stage != Stage::Over
    }

    fn is_wrong(&self, view: &View) -> bool {
        self.goes() && holds(&self.action, view) == Some(false)
    }
}

/// What was set before and may go along with what comes: all that was chosen, and what this call filled in and the window
/// no longer shows, so that nobody can say whether it is still so.
pub(crate) fn gone(set: &[Filled], held: &[Held], view: &View) -> Vec<Held> {
    let gone = set.iter().filter(|f| f.goes() && holds(&f.action, view).is_none());
    let filled = gone.filter_map(|f| {
        Some(Held {
            said: along(&f.left)?,
            c: f.left.clone(),
            risks: Vec::new(),
            shows: true,
            over: false,
            dialog: None,
            waits: None,
        })
    });
    held.iter().cloned().chain(filled).collect()
}

/// Whether every field still shows what this call put there.
pub(crate) fn still_filled(set: &[Filled], view: &View) -> bool {
    !set.iter().any(|f| f.is_wrong(view))
}

/// Whether a field still holds what it was given. Nothing if it can't be seen.
pub(crate) fn holds(action: &Action, view: &View) -> Option<bool> {
    let was = action.control()?;
    let now = view.get(was.id).or_else(|| {
        // A page may have drawn it anew.
        let mut alike = view
            .controls
            .iter()
            .filter(|c| (c.role, &c.label, &c.place) == (was.role, &was.label, &was.place));
        alike.next().filter(|_| !was.label.is_empty() && alike.next().is_none())
    })?;
    Some(match action {
        Action::Write(_, text) => same_but_for_spacing(text, &now.value),
        Action::Set(_, n) => receipt::number(&now.value).is_none_or(|v| (v - n).abs() < 1e-6),
        Action::Pick { option, .. } => now.value == option.label,
        _ => true,
    })
}
