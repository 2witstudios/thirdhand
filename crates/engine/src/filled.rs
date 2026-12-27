//! What a call has filled in, read again before anything could send it off.

use crate::hands::{Action, Scope};
use crate::receipt::{self, Receipt, failed};
use crate::risk::quoted;
use crate::run::{Make, Run};
use crate::text::same_but_for_spacing;
use crate::view::View;

/// A field a step filled in, and what it held then.
#[derive(Clone)]
pub(crate) struct Filled {
    pub(crate) step: usize,
    pub(crate) action: Action,
    /// Held its text after a step that may have sent it off. Whatever is there later may be a new form.
    pub(crate) sent_off: bool,
}

impl<'a> Run<'a> {
    /// The action, with every field checked if it could send them off.
    pub(crate) fn ready(&mut self, make: &Make<'_, 'a>) -> Result<Action, Receipt> {
        let action = self.make(make)?;
        if !action.commits() || self.filled.is_empty() {
            return Ok(action);
        }
        // Coming to the action reads the window once more, and what was just checked may have changed.
        for _ in 0..3 {
            self.recheck()?;
            let action = self.make(make)?;
            if self.still_filled() {
                return Ok(action);
            }
        }
        Err(failed("What was filled in keeps changing, so this wasn't done."))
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
        let (at, marked, on) = (self.at, std::mem::take(&mut self.marked), self.on.take());
        let done = match action {
            Action::Pick { of, option } => self.pick(of, &option.label).map(drop),
            fill => self.carry_out(&|_| Ok(fill.clone())).map(|acted| drop(self.see(&acted))),
        };
        (self.at, self.marked, self.on) = (at, marked, on);
        done
    }
}

/// What this call filled in and the window no longer shows, so that nobody can say whether it is still so.
pub(crate) fn gone(filled: &[Filled], view: &View) -> Vec<String> {
    let gone = filled.iter().filter(|f| holds(&f.action, view).is_none());
    let told = |f: &Filled| {
        let what = match &f.action {
            Action::Write(_, text) => text.clone(),
            Action::Set(_, n) => n.to_string(),
            Action::Pick { option, .. } => option.label.clone(),
            _ => return None,
        };
        Some(format!("{}: {}", quoted(&f.action.control()?.label), quoted(&what)))
    };
    gone.filter_map(told).collect()
}

pub(crate) fn still_filled(filled: &[Filled], view: &View) -> bool {
    filled.iter().all(|f| holds(&f.action, view) != Some(false))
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
