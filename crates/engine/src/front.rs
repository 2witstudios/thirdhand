//! Borrowing the front from the person: whose turn it is, and what is judged again when it is ours.

use std::time::Duration;

use crate::clipboard::look;
use crate::done_on::{on_cursor, puts, sites};
use crate::engine::CHANGED;
use crate::filled::{gone, still_filled};
use crate::find::named;
use crate::guard::{Case, Permit, Verdict};
use crate::handing;
use crate::hands::{Action, Moment, Person, Scope, Ticket};
use crate::receipt::{Reason, Receipt, failed};
use crate::record::{Who, Window};
use crate::rules::By;
use crate::run::{Make, Run};
use crate::turns::{NoTurn, Turn, Turns};
use crate::watch::{Acted, DISABLED, Judged, Lease, NOTICE, Seen, Undone, Watch};

/// The front that the button of a window for files had: until when it is waited for, since when what was in front before
/// had been there, and since when the front is back.
pub(crate) struct Lent {
    until: Moment,
    before: Moment,
    back: Option<Moment>,
}

/// One time the front was borrowed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Borrowed {
    /// By which permit. The platform's record names the same.
    pub ticket: Ticket,
    /// The person's app at the time, by its run.
    pub from: Option<u64>,
    /// From when the app was called forward to when the system said it no longer is in front.
    pub took: Duration,
    /// What the system said of it in the end.
    pub back: Back,
    /// Whether a window that was minimised was put back for it. It stays there.
    pub put_back: bool,
}

/// Whether the front is the person's again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Back {
    /// The system says so.
    Returned,
    /// The app may still be in front.
    Kept,
    /// The system never said that the app came. An app can refuse to, and then there was nothing to give back; or the
    /// report is late, and then it goes back as soon as it is there.
    NeverCame,
}

impl Back {
    /// What the receipt says of it.
    pub(crate) fn words(self) -> Option<&'static str> {
        Some(match self {
            Back::Returned => return None,
            Back::Kept => {
                " The front couldn't be given back: a window of the app may still be in front of the person's."
            }
            Back::NeverCame => " The app was asked to come forward, and the system didn't say that it did.",
        })
    }
}

const PUT_BACK: &str = " All windows of the app were minimised, so one of them was put back.";
/// How long the button of a window for files is waited for once its app was in front: 0.2 to 0.6 s (run 52330135417).
const SEES: Duration = Duration::from_secs(1);

pub(crate) const THERE: &str = "The person is in this app now, so its button for the file wasn't pressed. Ask them to \
    press it, or try again when they are in another app.";
const UNSETTLED: &str = "What is in front hasn't settled, so the button for the file wasn't pressed. The file was chosen \
    and isn't sent yet: press only that button again.";
const FRONT: &str = "It works only in front";
pub(crate) const BUSY: &str = "the person is busy at the computer. Try again in a few seconds.";
const UNKNOWN: &str = "the system doesn't say which app is, so it couldn't be given back.";
const SYSTEM: &str =
    "the system is asking the person something, and nothing can come in front until they answer.";
const OURS: &str = "a window that was brought forward for an agent may still be in front of the person's: \
    its app isn't answering, or the system doesn't say where it is.";

/// Held while the front is borrowed: one app at a time, or the wrong window would be given back.
pub(crate) type OneFront = Turns<()>;

impl<'a> Run<'a> {
    /// Gets leave and does it, in front if it has to be.
    pub(crate) fn carry_out(&mut self, make: &Make<'_, 'a>) -> Result<Acted, Receipt> {
        let (mut tries, mut said, mut lent) = (0, (None, false), None);
        loop {
            tries += 1;
            self.still_behind(&mut lent)?;
            let permit = self.permit(make, &mut said)?;
            self.still_behind(&mut lent)?;
            self.refs.borrow_mut().acts();
            self.refs.borrow_mut().held.acts(&self.watch.app, &permit, &self.seen, self.at);
            let noted = self.table.noted();
            self.table.note(self.at, permit.by(), true);
            let done = if lent.is_none() && self.only_in_front(permit.action()) {
                Err(Undone::Needs { permit, front: true })
            } else {
                self.watch.act(permit, &self.seen)
            };
            let mut done = done.inspect_err(|_| self.table.take_back(noted));
            // What takes the keyboard for a moment can still turn out to need the front.
            while let Err(Undone::Needs { permit, front }) = done {
                done = self.lent_once(permit, make, front, &mut lent);
            }
            self.opened.extend(self.watch.unfolding.last.take().map(|of| (of.id, (self.at, of))));
            // Trial only.
            let kind = match &done {
                Ok(_) => "done",
                Err(Undone::Over(_)) => "Over",
                Err(Undone::Changed) => "Changed",
                Err(Undone::Needs { front: true, .. }) => "Needs the front",
                Err(Undone::Needs { .. }) => "Needs the keyboard",
            };
            eprintln!("TRY {tries} {kind}");
            match done {
                Ok(acted) => {
                    handing::typed(self.table, &acted);
                    return Ok(self.refs.borrow_mut().uses(acted));
                }
                Err(Undone::Over(receipt)) => return Err(receipt),
                // It isn't what was judged: judge what it is now.
                Err(_) if tries < 3 || lent.as_ref().is_some_and(|l| self.watch.now() < l.until) => {
                    self.look(Scope::Visible)?
                }
                Err(_) => return Err(failed("It keeps changing, so it wasn't used.")),
            }
        }
    }

    /// Does what waits for the person's hands to be still: in front what won't work from behind, and from behind what only
    /// takes their keyboard for a moment. Our turn may take a while to come, so what was judged before that is read and
    /// judged once more. The leave it had still counts, if it is the same.
    pub(crate) fn later(&mut self, permit: Permit, make: &Make<'_, 'a>, lend: bool) -> Result<Acted, Undone> {
        // Before anybody is waited for or asked.
        self.watch.go_on().map_err(Undone::Over)?;
        let (_, yes) = permit.unspent();
        let by = self.may_come_forward().map_err(Undone::Over)?;
        let what = if lend { FRONT } else { "It takes the keyboard for a moment" };
        let _one = self.turn(what).map_err(Undone::Over)?;
        self.look(Scope::Visible).map_err(Undone::Over)?;
        let action = self.make(make).map_err(Undone::Over)?;
        if action.commits() && !still_filled(&self.set, &self.seen) {
            return Err(Undone::Changed);
        }
        self.grabbed |= !lend || matches!(action, Action::Unfold(_));
        let began = self.watch.now();
        let Verdict::Go(mut permit) = self.judge(action, yes.as_ref()) else { return Err(Undone::Changed) };
        let forward = self.forward().map_err(Undone::Over)?;
        let before = self.table.noted();
        self.table.note(self.at, &by, true);
        self.refs.borrow_mut().held.acts(&self.watch.app, &permit, &self.seen, self.at);
        if !lend {
            self.table.note(self.at, permit.by(), true);
            let still = self.watch.are_still().inspect(|at| permit.pause(*at));
            let acted = still.and_then(|_| self.watch.act(permit, &self.seen));
            self.watch.linger();
            return acted.inspect_err(|_| self.table.take_back(before));
        }
        let puts = self.table.puts() || puts(permit.action());
        let judged = Judged { seen: self.seen.clone(), takes: self.watch.now().since(began), puts };
        let (app, marked, filled) = (self.watch.app.clone(), self.marked, &self.set);
        let hands = self.watch.hands;
        let came = self.table.noted();
        let judge = |permit: Permit, view: &Seen, now| {
            let (mut action, yes) = permit.unspent();
            on_cursor(&action).then(|| self.cursor.set(view.focus));
            view.aim(&mut action);
            // Whoever would allow it on another website.
            let on = |on: &Vec<_>| sites(&app, &action, view).iter().all(|s| on.contains(s));
            let sound = self.on.as_ref().is_none_or(on) && (!action.commits() || still_filled(filled, view));
            // Another of the name that the step went by came: which one is meant is looked for afresh.
            // A key and a menu item aren't found by a control's name.
            let twins = |v: &Seen| named(&self.target, v).len();
            let by_name = !matches!(action, Action::Keys(..) | Action::Menu(_));
            let other = twins(view) > twins(&self.seen) || self.refs.borrow().another(&self.target, view);
            let sound = sound && !(by_name && other);
            let stood = self.refs.borrow().stood(action.control());
            let gone = gone(filled, &self.refs.borrow().held.all, view);
            self.table.strange.set(self.refs.borrow().strange(view));
            self.table.pastes.set(look(hands, self.table, &app, &action, view));
            let case = Case { app: app.clone(), action, view, gone: &gone, marked, stood, now };
            let Verdict::Go(permit) = self.guard.judge(self.table, case, yes.as_ref()) else { return None };
            self.refs.borrow_mut().held.acts(&app, &permit, view, self.at);
            // It may be other rules that let it through as it is now.
            self.table.take_back(came);
            self.table.note(self.at, permit.by(), true);
            Some(permit).filter(|_| sound)
        };
        let times = self.watch.borrowed.borrow().len();
        let lease = self.watch.borrow(forward, &self.seen).inspect_err(|_| self.table.take_back(before));
        let acted = lease.and_then(|lease| {
            self.table.note(self.at, permit.by(), true);
            lease.act(permit, judged, &judge).inspect_err(|_| self.table.take_back(came))
        });
        self.note_kept(times);
        acted
    }

    /// The same, where the button of a window for files can have to see what is chosen in front before it works, and then does
    /// from behind too, a moment later. It gets the front once. What was sent and got no answer is done, and never comes here.
    pub(crate) fn lent_once(
        &mut self,
        permit: Permit,
        make: &Make<'_, 'a>,
        front: bool,
        lent: &mut Option<Lent>,
    ) -> Result<Acted, Undone> {
        if let Some(Lent { until, .. }) = *lent {
            self.watch.pause(self.watch.now() + NOTICE).map_err(Undone::Over)?;
            let over = self.watch.now() >= until;
            return Err(if over { Undone::Over(failed(DISABLED)) } else { Undone::Changed });
        }
        let its = permit.action().control().and_then(|c| self.opens(c.id));
        let opens = front && its.is_some_and(|w| w.asleep);
        let before = self.watch.person().front.since;
        let times = self.watch.borrowed.borrow().len();
        let done = self.later(permit, make, front);
        if opens && done.is_err() && self.watch.borrowed.borrow().len() > times {
            *lent = Some(Lent { until: self.watch.now() + SEES, before, back: None });
            return Err(Undone::Changed);
        }
        done
    }

    /// Waits until the front that such a button had is back, and sees to it that nothing has happened to it since: the
    /// person may have been there, however short, and have chosen something else.
    fn still_behind(&mut self, lent: &mut Option<Lent>) -> Result<(), Receipt> {
        let Some(Lent { until, before, back }) = lent else { return Ok(()) };
        loop {
            let (front, run) = (self.watch.person().front, Some(self.watch.app.run));
            let ours = matches!(front.by, Who::Us(_));
            if front.theirs == run {
                return Err(failed(THERE));
            }
            // The app never came, as far as is known yet.
            if front.app != run && front.since == *before {
                return Ok(());
            }
            if front.app != run && *back.get_or_insert(front.since) == front.since && ours {
                return Ok(());
            }
            if self.watch.now() >= *until {
                return Err(failed(UNSETTLED));
            }
            self.watch.pause(self.watch.now() + NOTICE)?;
        }
    }

    /// Whether it isn't even tried from behind.
    pub(crate) fn only_in_front(&self, action: &Action) -> bool {
        // What is put somewhere has to be seen to go there. A key is tried all the same: the platform may refuse it at once.
        let pastes = !matches!(action, Action::Keys(..)) && (self.table.puts() || puts(action));
        let unsaid = pastes && self.seen.focus.is_none();
        let found = on_cursor(action) && self.cursor.get().is_some();
        (self.stays_in_front || unsaid || found) && !matches!(action, Action::Fold(_))
    }

    /// Notes for this step's receipt what became of the front in the borrowings since the first few.
    fn note_kept(&mut self, times: usize) {
        let since = self.watch.borrowed.borrow()[times..].to_vec();
        let worst = [Back::Kept, Back::NeverCame].into_iter().find(|b| since.iter().any(|s| s.back == *b));
        self.more.extend(worst.and_then(Back::words).map(|said| (self.at, said)));
        self.more.extend(since.iter().find(|s| s.put_back).map(|_| (self.at, PUT_BACK)));
        self.watch.linger();
    }

    /// Waits until the person's hands are still and no other agent has the front. Never for the one
    /// while having the other.
    fn turn(&mut self, what: &str) -> Result<Turn<'a, ()>, Receipt> {
        let still = self.watch.limits.still;
        loop {
            self.watch.until_still(still, what)?;
            let one = self.one_front.take(self.watch.limits.their_turn, &|| self.watch.halted());
            let one = one.map_err(|no| match no {
                NoTurn::Halted(why) => failed(why),
                NoTurn::Taken => failed("Another agent has the front. Try again in a moment."),
            })?;
            if self.watch.unready(still).is_none() {
                return Ok(one);
            }
        }
    }

    fn forward(&self) -> Result<Permit, Receipt> {
        match self.judge(Action::Front, None) {
            Verdict::Go(permit) => Ok(permit),
            _ => Err(failed("The app may not be brought forward any more.")),
        }
    }

    /// Whether the rules let the app come forward, and which. The person may be asked, so not while anyone waits for
    /// the front.
    fn may_come_forward(&mut self) -> Result<Vec<By>, Receipt> {
        for _ in 0..3 {
            match self.judge(Action::Front, None) {
                Verdict::Go(permit) => return Ok(permit.by().to_vec()),
                Verdict::Never(no) => return Err(self.refused(no)),
                // It holds for the rest of the call.
                Verdict::Ask(question) => drop(self.ask(question)?),
            }
        }
        Err(failed(CHANGED))
    }

    /// The `front` step: looks whether the app can come forward, and has what follows done there.
    pub(crate) fn front(&mut self) -> Result<Receipt, Receipt> {
        let by = self.may_come_forward()?;
        self.stays_in_front = true;
        for _ in 0..3 {
            let _one = self.turn(FRONT)?;
            let forward = self.forward()?;
            let (times, noted) = (self.watch.borrowed.borrow().len(), self.table.noted());
            self.table.note(self.at, &by, true);
            let seen = self.watch.borrow(forward, &self.seen).map(Lease::seen);
            self.note_kept(times);
            match seen.inspect_err(|_| self.table.take_back(noted)) {
                Ok(seen) => return Ok(seen),
                Err(Undone::Over(receipt)) => return Err(receipt),
                Err(_) => {}
            }
        }
        Err(Receipt::Failed(Reason::new("The app couldn't be brought forward.")))
    }
}

impl Watch<'_> {
    /// Why no app can come in front now, if none can: the person's hands have to be still for so long, and it has to be
    /// known whom to give the front back to.
    pub(crate) fn unready(&self, still: Duration) -> Option<&'static str> {
        let Person { front, idle } = self.person();
        match (front.theirs, front.app) {
            (None, _) => Some(UNKNOWN),
            (_, None) => Some(SYSTEM),
            _ if front.window != Window::Theirs => Some(OURS),
            _ => (idle < still).then_some(BUSY),
        }
    }

    /// Waits until one can, as long as it is worth it. `what` says why that is needed.
    pub(crate) fn until_still(&mut self, still: Duration, what: &str) -> Result<(), Receipt> {
        let patience = self.now() + self.limits.their_turn;
        while let Some(why) = self.unready(still) {
            if self.now() >= patience {
                return Err(failed(format!("{what}, and {why}")));
            }
            let rest = still.saturating_sub(self.person().idle);
            let rest = if why == BUSY { rest.max(Duration::from_millis(1)) } else { NOTICE };
            self.pause(self.now() + rest)?;
        }
        Ok(())
    }

    /// Since when it is known that the person's hands are still.
    pub(crate) fn are_still(&self) -> Result<Moment, Undone> {
        let now = self.now();
        if self.unready(self.limits.still).is_some() { Err(Undone::Changed) } else { Ok(now) }
    }
}
