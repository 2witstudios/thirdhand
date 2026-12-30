//! The only code that touches the platform. What it hands out can't be made anywhere else: a [`Seen`]
//! was read from the app, an [`Acted`] was done with a permit, a [`Lease`] is the front, borrowed.

use std::cell::RefCell;
use std::collections::HashSet;
use std::time::Duration;

use crate::clicks::Clicks;
use crate::done_on::UNTOLD;
use crate::engine::{Engine, Limits};
use crate::front::{Back, Borrowed};
use crate::guard::Permit;
use crate::hands::{
    Action, Answer, App, Event, Hands, LONGEST_CALL, Menu, MenuItem, Moment, Person, Scope, Ticket, Trouble,
    What,
};
use crate::place::Place;
use crate::reach::{blind, cursor};
use crate::receipt::{Evidence, Reason, Receipt, failed, unread};
use crate::record::{Front, Who, Window};
use crate::unfolding::Unfolding;
use crate::view::{Id, View};

/// How long a cancelled call can go unnoticed.
pub(crate) const NOTICE: Duration = Duration::from_millis(20);
/// When nothing is heard, look anyway: apps don't announce everything.
const LOOK_ANYWAY: Duration = Duration::from_millis(200);
/// How long to wait for the system to say that the front is back: before asking once more, and after that.
const RETURNS: [Duration; 2] = [Duration::from_millis(100), Duration::from_millis(300)];
pub(crate) const GONE: &str = "The app is no longer running.";
pub(crate) const HANGS: &str = "The app doesn't answer.";
const LATE: &str = "The app didn't come forward in time.";
/// While the front is borrowed the time can also be too short for an app that is only slow.
const NO_TIME: &str = "There wasn't enough time in front; nothing was done. Try once more. If that fails too, the \
    window probably has too much in it to be read in that time: use one with less in it, such as a smaller web page, or \
    ask the person to do it.";
pub(crate) const DISABLED: &str = "It stayed disabled, even with the app in front.";
const TOO_LARGE: &str =
    "Its window changed as it came forward, and is too large to be judged again in the time there is.";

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
    /// What it was to paste into a page, if it may.
    pub(crate) pastes: Option<crate::clipboard::Pastes>,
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
    pub(crate) hands: &'a dyn Hands,
    pub(crate) app: App,
    pub(crate) limits: &'a Limits,
    /// Why to stop now, if there is a reason.
    halt: &'a dyn Fn() -> Option<&'static str>,
    pub(crate) heard: Heard,
    pub(crate) clicks: &'a Clicks,
    pub(crate) borrowed: RefCell<Vec<Borrowed>>,
    /// When the first key of the person's came that may have gone to the app, of those heard of in this call.
    pub(crate) key: Option<Moment>,
    pub(crate) unfolding: Unfolding,
    /// Controls that were given something their app may not have heard of. Kept between calls.
    doubts: &'a Doubts,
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
        let (heard, borrowed, unfolding) = (Heard::default(), RefCell::default(), Unfolding::default());
        Watch { hands: &**hands, app, limits, halt, heard, clicks, borrowed, key: None, unfolding, doubts }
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
        self.patiently(end, false, unread, |watch, until| watch.hands.read(&watch.app, scope, until))
            .map(Seen::of)
    }

    /// Once, and no later than this: while the front is borrowed there is no time for more.
    fn read_until(&self, scope: Scope, until: Moment) -> Result<Seen, Receipt> {
        self.check()?;
        let unread = |why| if matches!(why, Trouble::Hung) { failed(NO_TIME) } else { unread(why) };
        self.hands.read(&self.app, scope, until).map(Seen::of).map_err(unread)
    }

    pub(crate) fn menu(&mut self, which: Menu<'_>) -> Result<Vec<MenuItem>, Receipt> {
        let end = self.now() + self.limits.answer;
        self.patiently(end, true, unread, |watch, until| watch.hands.menu(&watch.app, which, until))
    }

    /// Asks again while the app doesn't answer: many are slow the first time they are read. Only for what
    /// changes nothing, since an app that didn't answer may still have done what it was asked. `opens`: a menu may open for it.
    fn patiently<T>(
        &mut self,
        end: Moment,
        opens: bool,
        unread: impl Fn(Trouble) -> Receipt,
        ask: impl Fn(&Watch<'a>, Moment) -> Result<T, Trouble>,
    ) -> Result<T, Receipt> {
        loop {
            let may = if opens { self.go_on() } else { self.check() };
            may?;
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
        let keys = events.iter().filter(|e| e.what == What::KeyWent).map(|e| e.at);
        self.key = self.key.into_iter().chain(keys).min();
        let handled = |e: &Event| if let What::Handled(ticket) = e.what { Some(ticket) } else { None };
        self.heard.0.extend(events.iter().filter_map(handled));
        // After all the others: a key can be what ended it.
        if events.iter().any(|e| e.what == What::Quit) { Err(failed(GONE)) } else { Ok(!events.is_empty()) }
    }

    /// This page is to bring a window for files.
    pub(crate) fn awaits(&self, page: &Place) {
        self.hands.awaits(&self.app, page);
    }

    /// Spends a permit. The one place in the engine where something is done to an app.
    pub(crate) fn act(&mut self, permit: Permit, before: &Seen) -> Result<Acted, Undone> {
        self.spend(permit, before, self.now() + LONGEST_CALL, HANGS)
    }

    fn spend(&mut self, mut permit: Permit, seen: &Seen, until: Moment, hung: &str) -> Result<Acted, Undone> {
        // A list of ours is closed whatever came.
        let may = if matches!(permit.action(), Action::Fold(_)) { self.check() } else { self.go_on() };
        may.map_err(Undone::Over)?;
        let (ticket, action, goes) = (permit.ticket(), permit.action().clone(), permit.goes().to_owned());
        debug_assert_eq!(permit.app().run, self.app.run, "a permit for another app");
        seen.as_read(&mut permit);
        let needs = |mut permit: Permit, front| {
            seen.as_judged(&mut permit);
            // A pause isn't waited for twice.
            Undone::Needs { front: front || permit.paused().is_some(), permit }
        };
        let pastes = self.as_copied(&permit)?;
        let done = self.hands.act(permit, until);
        self.unfolding.note(&action, ticket, &done, &self.heard);
        match done {
            Ok(answer) => {
                let mut doubts = self.doubts.0.borrow_mut();
                let control = action.control().map(|c| c.id);
                let doubted = control.is_some_and(|c| doubts.contains(&c));
                if let (Some(c), Answer::Shown | Answer::Silent) = (control, answer) {
                    doubts.insert(c);
                }
                let (done, before) = (self.now(), seen.clone());
                Ok(Acted { action, answer, ticket, done, before, doubted, goes, pastes })
            }
            Err(Trouble::NeedsFront(permit)) => Err(needs(permit, true)),
            Err(Trouble::NeedsPause(permit)) => Err(needs(permit, false)),
            Err(Trouble::Changed) => Err(Undone::Changed),
            Err(Trouble::Gone) => Err(Undone::Over(failed("It went away as it was being used."))),
            Err(Trouble::Disabled) => Err(Undone::Over(failed("It is disabled."))),
            Err(Trouble::Hung) => Err(Undone::Over(failed(hung))),
            Err(Trouble::Cannot(why)) => Err(Undone::Over(failed(why))),
        }
    }

    /// Starts the app. There is no window yet that could have been read before.
    pub(crate) fn start(&mut self, permit: Permit) -> Result<(), Receipt> {
        match self.act(permit, &Seen::of(View::default())) {
            Ok(_) => Ok(()),
            Err(Undone::Over(receipt)) => Err(receipt),
            Err(_) => Err(failed("It couldn't be opened.")),
        }
    }

    /// Borrows the front, if the person's hands are still.
    ///
    /// The lease holds on to the watch, and [`Watch::pause`] and everything built on it needs the watch
    /// too: waiting with the front borrowed doesn't compile.
    pub(crate) fn borrow<'w>(&'w mut self, forward: Permit, before: &Seen) -> Result<Lease<'w, 'a>, Undone> {
        let (began, from, ticket) = (self.are_still()?, self.person().front.theirs, forward.ticket());
        let mut lease = Lease { watch: self, began, from, ticket, asked: true, put_back: false };
        let end = lease.end();
        let came = lease.watch.spend(forward, before, end, LATE);
        let late = |no: &Undone| matches!(no, Undone::Over(Receipt::Failed(why)) if why.words == LATE);
        lease.asked = came.as_ref().err().is_none_or(late);
        lease.put_back = came?.answer == Answer::PutBack;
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
    /// Whether it needs to be told what the cursor is in.
    pub(crate) puts: bool,
}

/// Why nothing was done.
#[derive(Debug)]
pub(crate) enum Undone {
    /// It isn't what was judged any more, or the person began to type.
    Changed,
    /// It works only in front, or else takes the person's keyboard for a moment.
    Needs { permit: Permit, front: bool },
    /// It won't work.
    Over(Receipt),
}

/// The front, borrowed from the person for one action. Dropping it gives the front back.
pub(crate) struct Lease<'w, 'a> {
    watch: &'w mut Watch<'a>,
    began: Moment,
    from: Option<u64>,
    ticket: Ticket,
    /// Whether the app was asked to come, or may have been. Otherwise there is nothing to give back.
    asked: bool,
    put_back: bool,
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
        let Judged { mut seen, takes, puts } = judged;
        loop {
            let reads = self.watch.now();
            let read = self.watch.read_until(Scope::Visible, end);
            // Trial only.
            let (took, of) = (self.watch.now().since(reads).as_millis(), reads.since(self.began).as_millis());
            eprintln!("FRONT read {} in {took} ms, begun {of} ms after the lease; judging took {} ms", if read.is_ok() { "ok" } else { "NOT" }, takes.as_millis());
            let mut now = read.map_err(Undone::Over)?;
            let soon = self.watch.now() + Duration::from_millis(10);
            let mut late = TOO_LARGE;
            if puts && (now.focus.is_none() || blind(&cursor(&now))) {
                // It may take a moment to say, and name its window first. If it doesn't, the cursor is somewhere that can't be told.
                if soon + takes * 2 + NOTICE < end {
                    self.watch.listen(soon).map_err(Undone::Over)?;
                    continue;
                }
                now.recall(Some(Id(u64::MAX)));
                late = UNTOLD;
            }
            if !now.alike(&seen) {
                if self.watch.now() + takes * 2 >= end {
                    return Err(Undone::Over(failed(late)));
                }
                let from = self.watch.now();
                let again = judge(permit, &now, from);
                eprintln!("FRONT not alike: judged anew {} in {} ms", if again.is_some() { "go" } else { "NO" }, self.watch.now().since(from).as_millis());
                permit = again.ok_or(Undone::Changed)?;
                seen = now;
            }
            permit.pause(self.began);
            match self.watch.spend(permit, &seen, end, NO_TIME) {
                Err(Undone::Needs { permit: unused, .. }) if self.watch.now() < end => permit = unused,
                Err(Undone::Needs { .. }) => {
                    return Err(Undone::Over(failed(DISABLED)));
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
        self.watch.front_is(|front| front.app == Some(app) && front.window != Window::Asked, end);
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
        if !self.asked || std::thread::panicking() {
            return;
        }
        let began = self.began;
        let (app, mine) = (self.watch.app.run, self.from != Some(self.watch.app.run));
        let gone = |watch: &mut Watch<'_>, wait| {
            let until = watch.now() + wait;
            // If it hasn't said yet that ours came, what it says is from before that. The person may have called ours.
            let theirs = |f: Front| f.since > began && f.app.is_some_and(|a| a != app || f.by == Who::Person);
            // In an app that is their own it is another window that came, if any.
            watch.front_is(|f| if mine { theirs(f) } else { f.window == Window::Theirs }, until)
        };
        let back = gone(self.watch, RETURNS[0]) || {
            self.watch.hands.give_back();
            gone(self.watch, RETURNS[1])
        };
        let front = self.watch.person().front;
        let came = front.since > began || front.app.is_none_or(|a| a == app) && front.window != Window::Asked;
        let back = match (back, came) {
            (true, _) => Back::Returned,
            (false, true) => Back::Kept,
            (false, false) => Back::NeverCame,
        };
        let took = self.watch.now().since(began);
        let (from, ticket) = (self.from, self.ticket);
        self.watch.borrowed.borrow_mut().push(Borrowed { ticket, from, took, back, put_back: self.put_back });
    }
}
