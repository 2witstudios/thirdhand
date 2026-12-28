//! The only code that touches the platform. What it hands out can't be made anywhere else: a [`Seen`]
//! was read from the app, an [`Acted`] was done with a permit, a [`Lease`] is the front, borrowed.

use std::cell::RefCell;
use std::collections::HashSet;
use std::time::Duration;

use crate::clicks::Clicks;
use crate::engine::{Engine, Limits};
use crate::front::{Back, Borrowed};
use crate::guard::Permit;
use crate::hands::{
    Action, Answer, App, Hands, LONGEST_CALL, Menu, MenuItem, Moment, Person, Scope, Ticket, Trouble, What,
};
use crate::receipt::{Evidence, Reason, Receipt, failed};
use crate::record::{Front, Who};
use crate::view::{Id, View};

/// How long a cancelled call can go unnoticed.
const NOTICE: Duration = Duration::from_millis(20);
/// When nothing is heard, look anyway: apps don't announce everything.
const LOOK_ANYWAY: Duration = Duration::from_millis(200);
/// How long to wait for the system to say that the front is back: before asking once more, and after that.
const RETURNS: [Duration; 2] = [Duration::from_millis(100), Duration::from_millis(300)];
pub(crate) const BUSY: &str = "the person is busy at the computer. Try again in a few seconds.";
const TOO_LARGE: &str =
    "Its window changed as it came forward, and is too large to be judged again in the time there is.";
const UNKNOWN: &str = "the system doesn't say which app is, so it couldn't be given back.";
const SYSTEM: &str =
    "the system is asking the person something, and nothing can come in front until they answer.";

pub use crate::seen::Seen;

/// An action that was done, and the window as it was before.
#[derive(Debug)]
pub struct Acted {
    pub(crate) action: Action,
    pub(crate) answer: Answer,
    pub(crate) ticket: Ticket,
    /// When the platform was done with it. Evidence is newer.
    pub(crate) done: Moment,
    pub(crate) before: Seen,
    /// Its control already showed something its app may not know of, so what it shows proves less.
    pub(crate) doubted: bool,
    /// What went along with it, if somebody should know.
    pub(crate) goes: String,
}

/// The actions the app has said it handled.
#[derive(Debug, Default)]
pub struct Heard(HashSet<Ticket>);

impl Heard {
    pub(crate) fn handled(&self, ticket: Ticket) -> bool {
        self.0.contains(&ticket)
    }
}

/// One app, watched for the length of one call.
pub(crate) struct Watch<'a> {
    hands: &'a dyn Hands,
    pub(crate) app: App,
    pub(crate) limits: &'a Limits,
    /// Why to stop now, if there is a reason.
    halt: &'a dyn Fn() -> Option<&'static str>,
    pub(crate) heard: Heard,
    clicks: &'a Clicks,
    pub(crate) borrowed: RefCell<Vec<Borrowed>>,
    /// Controls that were given something their app may not have heard of. Kept between calls.
    doubts: &'a Doubts,
}

/// Why there is no answer to what was read.
fn unread(why: Trouble) -> Receipt {
    failed(match why {
        Trouble::Gone => "The app is no longer running.",
        _ => "The app doesn't answer.",
    })
}

/// Controls whose app may not know what they show.
#[derive(Debug, Default)]
pub(crate) struct Doubts(RefCell<HashSet<Id>>);

impl<'a> Watch<'a> {
    pub(crate) fn new(
        engine: &'a Engine,
        app: App,
        halt: &'a dyn Fn() -> Option<&'static str>,
        doubts: &'a Doubts,
    ) -> Watch<'a> {
        let Engine { hands, limits, clicks, .. } = engine;
        let (heard, borrowed) = (Heard::default(), RefCell::default());
        Watch { hands: &**hands, app, limits, halt, heard, clicks, borrowed, doubts }
    }

    pub(crate) fn now(&self) -> Moment {
        self.hands.now()
    }

    pub(crate) fn person(&self) -> Person {
        self.hands.person()
    }

    /// Fails when the person has stopped everything or the agent is gone.
    pub(crate) fn check(&self) -> Result<(), Receipt> {
        self.halted().map_or(Ok(()), |why| Err(failed(why)))
    }

    /// Why to stop now, if there is a reason.
    pub(crate) fn halted(&self) -> Option<&'static str> {
        (self.halt)()
    }

    pub(crate) fn read(&mut self, scope: Scope) -> Result<Seen, Receipt> {
        self.read_by(scope, self.now() + self.limits.answer)
    }

    /// Asks again until then, if it doesn't answer.
    pub(crate) fn read_by(&mut self, scope: Scope, end: Moment) -> Result<Seen, Receipt> {
        self.patiently(end, unread, |watch, until| watch.hands.read(&watch.app, scope, until)).map(Seen::of)
    }

    /// Once, and no later than this: while the front is borrowed there is no time for more.
    fn read_until(&self, scope: Scope, until: Moment) -> Result<Seen, Receipt> {
        self.check()?;
        self.hands.read(&self.app, scope, until).map(Seen::of).map_err(unread)
    }

    pub(crate) fn menu(&mut self, which: Menu<'_>) -> Result<Vec<MenuItem>, Receipt> {
        let unread = |_| failed("The app's menus couldn't be read.");
        let end = self.now() + self.limits.answer;
        self.patiently(end, unread, |watch, until| watch.hands.menu(&watch.app, which, until))
    }

    /// Asks again while the app doesn't answer: many are slow the first time they are read. Only for what
    /// changes nothing, since an app that didn't answer may still have done what it was asked.
    fn patiently<T>(
        &mut self,
        end: Moment,
        unread: impl Fn(Trouble) -> Receipt,
        ask: impl Fn(&Watch<'a>, Moment) -> Result<T, Trouble>,
    ) -> Result<T, Receipt> {
        loop {
            self.check()?;
            match ask(self, end.min(self.now() + LONGEST_CALL)) {
                Err(Trouble::Hung) if self.now() < end => {
                    self.pause(end.min(self.now() + NOTICE))?;
                }
                told => return told.map_err(unread),
            }
        }
    }

    /// Waits for something to happen in the app, until then at most. Never longer than it is wise to go
    /// without looking.
    pub(crate) fn pause(&mut self, until: Moment) -> Result<bool, Receipt> {
        let until = until.min(self.now() + LOOK_ANYWAY);
        loop {
            self.check()?;
            let something = self.listen(until.min(self.now() + NOTICE))?;
            if something || self.now() >= until {
                return Ok(something);
            }
        }
    }

    /// Whether something was heard of the app.
    pub(crate) fn listen(&mut self, until: Moment) -> Result<bool, Receipt> {
        let events = self.hands.events(&self.app, until);
        self.clicks.heard(&self.app, &events);
        for e in &events {
            match e.what {
                What::Handled(ticket) => drop(self.heard.0.insert(ticket)),
                What::Quit => return Err(failed("The app is no longer running.")),
                What::Changed | What::KeyWent | What::ClickLost | What::ClicksUnwatched => {}
            }
        }
        Ok(!events.is_empty())
    }

    /// What the person has to be told of their clicks in this app, by the answer that is about to be given.
    pub(crate) fn clicks(&mut self) -> Vec<&'static str> {
        // What became of one can be known only now.
        let _ = self.listen(self.now());
        self.clicks.told(&self.app)
    }

    /// Spends a permit. The one place in the engine where something is done to an app.
    pub(crate) fn act(&self, permit: Permit, before: &Seen) -> Result<Acted, Undone> {
        self.act_until(permit, before, self.now() + LONGEST_CALL)
    }

    fn act_until(&self, mut permit: Permit, before: &Seen, until: Moment) -> Result<Acted, Undone> {
        self.check().map_err(Undone::Over)?;
        let (ticket, action, goes) = (permit.ticket(), permit.action().clone(), permit.goes().to_owned());
        let app = permit.app().run;
        debug_assert_eq!(app, self.app.run, "a permit for another app");
        before.as_read(&mut permit);
        match self.hands.act(permit, until) {
            Ok(answer) => {
                let mut doubts = self.doubts.0.borrow_mut();
                let control = action.control().map(|c| c.id);
                let doubted = control.is_some_and(|c| doubts.contains(&c));
                if let (Some(c), Answer::Shown | Answer::Silent) = (control, answer) {
                    doubts.insert(c);
                }
                Ok(Acted { action, answer, ticket, done: self.now(), before: before.clone(), doubted, goes })
            }
            Err(Trouble::NeedsFront(mut permit)) => {
                before.as_judged(&mut permit);
                Err(Undone::NeedsFront(permit))
            }
            Err(Trouble::NeedsPause(mut permit)) => {
                before.as_judged(&mut permit);
                Err(Undone::NeedsPause(permit))
            }
            Err(Trouble::Changed) => Err(Undone::Changed),
            Err(Trouble::Gone) => Err(Undone::Over(failed("It went away as it was being used."))),
            Err(Trouble::Disabled) => Err(Undone::Over(failed("It is disabled."))),
            Err(Trouble::Hung) => Err(Undone::Over(failed("The app doesn't answer."))),
            Err(Trouble::Cannot(why)) => Err(Undone::Over(failed(why))),
        }
    }

    /// Starts the app. There is no window yet that could have been read before.
    pub(crate) fn start(&self, permit: Permit) -> Result<(), Receipt> {
        match self.act(permit, &Seen::of(View::default())) {
            Ok(_) => Ok(()),
            Err(Undone::Over(receipt)) => Err(receipt),
            Err(_) => Err(failed("It couldn't be opened.")),
        }
    }

    /// Why no app can come in front now, if none can: the person's hands have to be still for so long, and it has to be
    /// known whom to give the front back to.
    pub(crate) fn unready(&self, still: Duration) -> Option<&'static str> {
        let Person { front, idle } = self.person();
        match (front.theirs, front.app) {
            (None, _) => Some(UNKNOWN),
            (_, None) => Some(SYSTEM),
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

    /// Borrows the front, if the person's hands are still.
    ///
    /// The lease holds on to the watch, and [`Watch::pause`] and everything built on it needs the watch
    /// too: waiting with the front borrowed doesn't compile.
    pub(crate) fn borrow<'w>(&'w mut self, forward: Permit, before: &Seen) -> Result<Lease<'w, 'a>, Undone> {
        if self.unready(self.limits.still).is_some() {
            return Err(Undone::Changed);
        }
        let (began, from, ticket) = (self.now(), self.person().front.theirs, forward.ticket());
        let lease = Lease { watch: self, began, from, ticket };
        lease.watch.act_until(forward, before, lease.end())?;
        Ok(lease)
    }

    /// Waits until the system says so of the app in front, until then at most. Not [`pause`](Self::pause),
    /// which could outlast a lease and ends when the call does.
    fn front_is(&mut self, so: impl Fn(Front) -> bool, until: Moment) -> bool {
        loop {
            if so(self.person().front) {
                return true;
            }
            if self.now() >= until {
                return false;
            }
            // Whatever becomes of the app, the front is what counts here.
            let _ = self.listen(until.min(self.now() + Duration::from_millis(10)));
        }
    }
}

/// Judges what a permit is for once more, by this window and at this time.
pub(crate) type Judge<'j> = dyn Fn(Permit, &Seen, Moment) -> Option<Permit> + 'j;

/// A window something was judged by, and how long that took.
pub(crate) struct Judged {
    pub(crate) seen: Seen,
    pub(crate) takes: Duration,
}

/// Why nothing was done.
#[derive(Debug)]
pub(crate) enum Undone {
    /// It isn't what was judged any more, or the person began to type.
    Changed,
    /// It works only in front.
    NeedsFront(Permit),
    /// It works only in a pause of the person's.
    NeedsPause(Permit),
    /// It won't work.
    Over(Receipt),
}

/// The front, borrowed from the person for one action. Dropping it gives the front back.
pub(crate) struct Lease<'w, 'a> {
    watch: &'w mut Watch<'a>,
    began: Moment,
    from: Option<u64>,
    ticket: Ticket,
}

impl Lease<'_, '_> {
    /// When to stop, so that the front is back within the limit.
    fn end(&self) -> Moment {
        self.began + self.watch.limits.in_front()
    }

    /// Does one thing in front. An app takes a moment to notice that it is there; past the limit on
    /// borrowing, it is given up. A window can change as it comes forward, so before each try it is read,
    /// and if it isn't as it was, what is about to be done is judged by that. Judging can't be broken off,
    /// so it begins only if there is twice the time it took before.
    pub(crate) fn act(self, mut permit: Permit, judged: Judged, judge: &Judge<'_>) -> Result<Acted, Undone> {
        let end = self.end();
        let Judged { mut seen, takes } = judged;
        loop {
            let now = self.watch.read_until(Scope::Visible, end).map_err(Undone::Over)?;
            if !now.alike(&seen) {
                if self.watch.now() + takes * 2 >= end {
                    return Err(Undone::Over(failed(TOO_LARGE)));
                }
                permit = judge(permit, &now, self.watch.now()).ok_or(Undone::Changed)?;
                seen = now;
            }
            permit.pause(self.began);
            match self.watch.act_until(permit, &seen, end) {
                Err(Undone::NeedsFront(unused)) if self.watch.now() < end => permit = unused,
                Err(Undone::NeedsFront(_)) => {
                    return Err(Undone::Over(failed("It stayed disabled, even with the app in front.")));
                }
                done => return done,
            }
            // Not `pause`, which could outlast the lease.
            let soon = self.watch.now() + Duration::from_millis(10);
            self.watch.listen(soon.min(end)).map_err(Undone::Over)?;
        }
    }

    /// Whether the app is where a `front` step wanted it.
    pub(crate) fn seen(self) -> Receipt {
        let (app, end) = (self.watch.app.run, self.end());
        self.watch.front_is(|front| front.app == Some(app), end);
        match Evidence::front(&self.watch.person(), &self.watch.app, self.watch.now()) {
            Some(e) => Receipt::Confirmed(e),
            None => Receipt::Failed(Reason::new("The app didn't come forward.")),
        }
    }
}

impl Drop for Lease<'_, '_> {
    fn drop(&mut self) {
        self.watch.hands.give_back();
        // A second panic would end the whole program, so nothing more is tried then.
        if std::thread::panicking() {
            return;
        }
        let began = self.began;
        let (app, mine) = (self.watch.app.run, self.from != Some(self.watch.app.run));
        let gone = |watch: &mut Watch<'_>, wait| {
            let until = watch.now() + wait;
            // If it hasn't said yet that ours came, what it says is from before that. The person may have called ours.
            let theirs = |f: Front| f.app.is_some_and(|a| a != app || f.by == Who::Person);
            !mine || watch.front_is(|f| f.since > began && theirs(f), until)
        };
        let back = gone(self.watch, RETURNS[0]) || {
            self.watch.hands.give_back();
            gone(self.watch, RETURNS[1])
        };
        let front = self.watch.person().front;
        let came = front.since > began || front.app.is_none_or(|a| a == app);
        let back = match (back, came) {
            (true, _) => Back::Returned,
            (false, true) => Back::Kept,
            (false, false) => Back::NeverCame,
        };
        let took = self.watch.now().since(self.began);
        let Lease { from, ticket, .. } = *self;
        self.watch.borrowed.borrow_mut().push(Borrowed { ticket, from, took, back });
    }
}
