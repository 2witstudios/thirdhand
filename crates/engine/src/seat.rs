//! An agent's place in an app. One has it at a time, with what is known of the controls there. While a question to the
//! person rests, the place is free for others.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::find::Refs;
use crate::guard::{Ask, Question, Said};
use crate::hands::App;
use crate::rules::{Caller, Level};
use crate::text::shown;
use crate::turns::{NoTurn, Turn, Turns};
use crate::watch::Doubts;

/// What is kept about an app between calls: the numbers of its controls, and what they hold that it may not know of.
#[derive(Default)]
pub(crate) struct Chair {
    turns: Turns<(Refs, Doubts)>,
    /// Whether whoever has it waits for the person's answer.
    asking: AtomicBool,
}

/// Said of an app that somebody else has got meanwhile.
pub(crate) const LOST: &str = "Another agent is using the app by now.";

/// The person, as they are asked by whoever sits here.
pub(crate) struct Seat<'a> {
    chair: &'a Chair,
    person: &'a dyn Ask,
    halt: &'a dyn Fn() -> Option<&'static str>,
    /// How long to wait for another agent to be done.
    patience: Duration,
    pub(crate) refs: RefCell<Refs>,
    pub(crate) doubts: Doubts,
    turn: RefCell<Option<Turn<'a, (Refs, Doubts)>>>,
    /// Whether the place couldn't be had again.
    lost: Cell<bool>,
}

impl<'a> Seat<'a> {
    /// Sits down as soon as it is free. An error is what to tell the agent.
    pub(crate) fn take(
        chair: &'a Chair,
        app: &App,
        person: &'a dyn Ask,
        halt: &'a dyn Fn() -> Option<&'static str>,
        patience: Duration,
    ) -> Result<Seat<'a>, String> {
        let (refs, doubts, turn, lost) = Default::default();
        let seat = Seat { chair, person, halt, patience, refs, doubts, turn, lost };
        seat.sit().map_err(|no| match no {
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
        Ok(seat)
    }

    fn sit(&self) -> Result<(), NoTurn> {
        let mut turn = self.chair.turns.take(self.patience, self.halt)?;
        self.chair.asking.store(false, Ordering::SeqCst);
        let (refs, doubts) = std::mem::take(turn.it());
        self.refs.replace(refs);
        self.doubts.0.replace(doubts.0.into_inner());
        self.turn.replace(Some(turn));
        Ok(())
    }

    /// Lets others have it, with what is known.
    fn rise(&self, refs: Refs) {
        if let Some(mut turn) = self.turn.take() {
            *turn.it() = (refs, Doubts(self.doubts.0.take().into()));
        }
    }

    /// Why nothing more is seen or done there, if it isn't.
    pub(crate) fn away(&self) -> Option<&'static str> {
        self.lost.get().then_some(LOST)
    }
}

/// However the work ends, the next one knows what is known.
impl Drop for Seat<'_> {
    fn drop(&mut self) {
        self.rise(self.refs.take());
    }
}

impl Ask for Seat<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        self.chair.asking.store(true, Ordering::SeqCst);
        let said = self.person.ask(question, over);
        self.chair.asking.store(false, Ordering::SeqCst);
        said
    }

    fn rests(&self, mut busy: bool, over: &dyn Fn() -> bool) -> Said {
        // The numbers stay known here as well, for the answer to a call that ends like that.
        self.rise(self.refs.borrow().clone());
        loop {
            let said = self.person.rests(busy, over);
            let sits = self.sit().is_ok();
            // They opened it while another agent is at work there.
            busy = !sits && said == Said::Opened && !over();
            if !busy {
                self.lost.set(!sits);
                return said;
            }
        }
    }

    fn newest(&self) -> Option<Caller> {
        self.person.newest()
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.person.allows(app, level, over)
    }
}
