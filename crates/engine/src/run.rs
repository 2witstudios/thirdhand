//! One list of steps in one app: what every step goes through, whatever it does.
//!
//! find → judge → do → see. `steps` says what each kind of step does on that way.

use std::cell::RefCell;
use std::collections::HashSet;

use crate::done_on::{page_missing, places};
use crate::engine::{CHANGED, Going};
use crate::filled::{Filled, gone};
use crate::find::Refs;
use crate::front::OneFront;
use crate::guard::{Case, Guard, No, Permit, Question, Verdict, Yes};
use crate::hands::{Action, Moment, Scope};
use crate::place::{Place, Site};
use crate::receipt::{self, Evidence, Reason, Receipt, failed};
use crate::step::Step;
use crate::table::Table;
use crate::told::Told;
use crate::view::{Control, View};
use crate::watch::{Acted, Seen, Undone, Watch};

/// Before a question whose first yes no longer counts.
const AGAIN: &str = "Something changed since your yes, so once more: ";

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
    /// When each step began.
    pub(crate) began: Vec<Moment>,
    /// The websites the step is done on, once that was judged.
    pub(crate) on: Option<Vec<Site>>,
    /// What the steps set, each control once.
    pub(crate) set: Vec<Filled>,
    /// What else the receipts say: of the front, and of a list that stays open.
    pub(crate) more: Vec<(usize, &'static str)>,
    /// Whether a list of ours has had the person's keyboard since it was last listened for their keys.
    pub(crate) grabbed: bool,
    /// The control whose options are showing because of us.
    pub(crate) unfolded: Option<Control>,
    /// Every control whose options we asked for. A press that got no answer can still be done, long after another was.
    pub(crate) opened: Vec<Control>,
    /// Since a `front` step, until a `wait`.
    pub(crate) stays_in_front: bool,
    /// The window before the last step that did something, so a `wait` knows what is new.
    pub(crate) before_last: Option<Told>,
    /// How long an answer to it can take, if it has no state of its own to show.
    pub(crate) due: Option<Moment>,
    /// What the app said on the way, with the step it came after.
    pub(crate) said: Vec<(usize, String)>,
    /// Options that were showing and are closed again, and what went along with a step.
    pub(crate) noted: Vec<(usize, String)>,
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
            began: Vec::new(),
            on: None,
            set: Vec::new(),
            more: Vec::new(),
            grabbed: false,
            unfolded: None,
            opened: Vec::new(),
            stays_in_front: false,
            before_last: None,
            due: None,
            said: Vec::new(),
            noted: Vec::new(),
        })
    }

    /// Does the steps until one stops the list. There is a receipt for each that was started.
    pub(crate) fn all(&mut self, steps: &[Step]) -> Vec<Receipt> {
        let mut receipts: Vec<Receipt> = Vec::new();
        for (i, step) in steps.iter().enumerate() {
            (self.at, self.marked, self.on, self.due) = (i + 1, step.risky, None, None);
            self.table.step = self.at;
            self.began.push(self.watch.now());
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

    /// The control a step means. The one before may still be bringing it up, or the page it is on is still loading.
    pub(crate) fn find(&mut self, target: &str) -> Result<Control, Receipt> {
        let (appear, open) = (self.watch.limits.appear, self.watch.limits.open);
        let (mut began, mut calm) = (self.watch.now(), self.watch.now());
        loop {
            self.look(Scope::Visible)?;
            if self.told.loading {
                calm = self.watch.now();
            }
            let end = (calm + appear).min(began + open);
            let found = self.refs.borrow().find(target, &self.told).map(|c| c.id);
            // What the agent knows of it can be less than there is.
            let found = found.map(|id| self.seen.get(id).cloned().unwrap_or_default());
            match found {
                // It may be on the page of a website that nobody has been asked about.
                Err(_) if self.enter(end)? => (began, calm) = (self.watch.now(), self.watch.now()),
                Err(m) if m.may_come && self.watch.now() < end => drop(self.watch.pause(end)?),
                found => return found.map_err(Receipt::from),
            }
        }
    }

    fn page_missing(&self, action: &Action) -> bool {
        page_missing(&self.watch.app, action, &self.seen)
    }

    /// Waits for the page that a browser's own button or key is about. Not for ever: some windows never show one, and then
    /// nobody can tell which website it is.
    fn page_shown(&mut self, action: &Action) -> Result<(), Receipt> {
        let (began, limits) = (self.watch.now(), &self.watch.limits);
        let (soon, busy) = (began + limits.prove, began + limits.busy);
        while self.page_missing(action) {
            let end = if self.seen.loading { busy } else { soon };
            if self.watch.now() >= end {
                break;
            }
            self.watch.pause(end)?;
            self.look(Scope::Visible)?;
        }
        Ok(())
    }

    /// Leave to do what `make` comes to, which is asked again whenever time has passed: first for being where it is
    /// done, then for the step. What the person said, and whether they were asked again, holds for all its tries.
    fn permit(&mut self, make: &Make<'_, 'a>, said: &mut (Option<Yes>, bool)) -> Result<Permit, Receipt> {
        let (yes, again) = said;
        loop {
            let mut action = self.ready(make)?;
            if yes.is_none() && self.page_missing(&action) {
                self.page_shown(&action)?;
                action = self.ready(make)?;
            }
            let mut question = match self.judge(action, yes.as_ref()) {
                Verdict::Go(permit) => return Ok(permit),
                Verdict::Never(no) => return Err(self.refused(no)),
                Verdict::Ask(question) => question,
            };
            // The person's yes was for something else, so they are asked once more, and told so.
            if yes.as_ref().is_some_and(|y| !y.is_for_all_steps()) {
                if *again {
                    return Err(failed(CHANGED));
                }
                *again = true;
                question.what.insert_str(0, AGAIN);
                question.first.insert_str(0, AGAIN);
            }
            // An open list would have the person's keys for as long as they think.
            let unfolded = self.unfolded.clone();
            self.fold()?;
            // It can come up again meanwhile, if the app was slow.
            *yes = Some(self.ask(question).inspect_err(|_| self.unfolded.clone_from(&unfolded))?);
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
        // Which website it is will be told by the page that comes, and the step is judged by it then.
        if self.on.is_none() && self.page_missing(&action) {
            return Ok(action);
        }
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
        self.watch.go_on()?;
        // The question says all there is to say, which can be more than the agent may hear.
        let what = if self.told.whole { question.what.as_str() } else { "more than you may see" };
        let seen = vec![format!("asked: {what}")];
        let yes = self.guard.ask(self.call.person, self.table, question, &|| self.watch.check().is_err());
        self.watch.check()?;
        yes.map_err(|no| Receipt::Refused(Reason::new(no).seeing(seen)))
    }

    /// A rule says no.
    pub(crate) fn refused(&mut self, no: No) -> Receipt {
        Receipt::Refused(Reason::new(self.table.refuse(self.at, no)))
    }

    /// Asks for the website of the page in the window, if that is one to ask for. Whether it can be read now. Until `soon`
    /// nobody is asked about one that can't be told: its page may only be on its way.
    pub(crate) fn enter(&mut self, soon: Moment) -> Result<bool, Receipt> {
        let page = self.told.withheld.iter().find(|w| w.place.pages().len() == 1);
        let Some(page) = page.map(|w| w.place.clone()) else { return Ok(false) };
        if page.sites() == [&Site::Untold] && self.watch.now() < soon {
            return Ok(false);
        }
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
        let gone = gone(&self.set, &self.seen);
        let case = Case {
            app: self.watch.app.clone(),
            view: &self.seen,
            gone: &gone,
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
        let (mut tries, mut said) = (0, (None, false));
        loop {
            tries += 1;
            let permit = self.permit(make, &mut said)?;
            self.refs.borrow_mut().acts();
            if let Action::Unfold(of) = permit.action() {
                self.opened.push(of.clone());
            }
            let noted = self.table.noted();
            self.table.note(self.at, permit.by(), true);
            let done = if self.stays_in_front && !matches!(permit.action(), Action::Fold(_)) {
                Err(Undone::Needs { permit, front: true })
            } else {
                self.watch.act(permit, &self.seen)
            };
            let mut done = done.inspect_err(|_| self.table.take_back(noted));
            // What takes the keyboard for a moment can still turn out to need the front.
            while let Err(Undone::Needs { permit, front }) = done {
                done = self.later(permit, make, front);
            }
            match done {
                Ok(acted) => return Ok(acted),
                Err(Undone::Over(receipt)) => return Err(receipt),
                // It isn't what was judged: judge what it is now.
                Err(_) if tries < 3 => self.look(Scope::Visible)?,
                Err(_) => return Err(failed("It keeps changing, so it wasn't used.")),
            }
        }
    }

    /// Does it, and looks until something proves it or nothing will.
    pub(crate) fn do_and_see(&mut self, make: &Make<'_, 'a>) -> Result<Receipt, Receipt> {
        let acted = self.carry_out(make)?;
        self.before_last = Some(Told::of(&acted.before, &self.watch.app, self.table));
        self.due = receipt::shows_elsewhere(&acted).then_some(acted.done + self.watch.limits.prove);
        if acted.action.commits() && !acted.goes.is_empty() {
            // It can be more than the agent may hear.
            let whole = self.before_last.as_ref().is_some_and(|told| told.whole);
            let goes = if whole { acted.goes.as_str() } else { "more than you may see" };
            self.noted.push((self.at, format!("what may have gone along: {goes}")));
        }
        let receipt = self.see(&acted);
        self.remember(&acted, &receipt);
        Ok(receipt)
    }

    pub(crate) fn see(&mut self, acted: &Acted) -> Receipt {
        let end = acted.done + self.watch.limits.prove;
        // Whether anything changed is told of what the agent may see, and of nothing else.
        let before = Told::of(&acted.before, &self.watch.app, self.table);
        // It is done: whatever goes wrong now, it can't be called undone.
        let unseen = |why: Reason| {
            let words = format!("It was done, but not seen: {}", why.words);
            Receipt::Sent(Reason::new(words).done().stopping())
        };
        loop {
            if let Err(Receipt::Failed(why)) = self.look(Scope::Visible) {
                return unseen(why);
            }
            let changed = !self.told.same(&before);
            if let Some(evidence) = Evidence::find(acted, &self.seen, &self.watch.heard, changed) {
                return Receipt::Confirmed(evidence);
            }
            let hope = receipt::may_come(acted, &self.seen, &self.watch.heard);
            // With no hope of proof, still see what comes of it. What has a state to show is as asked then.
            let answered = !hope && (changed || !receipt::by_word(acted));
            if answered || self.watch.now() >= end {
                return receipt::unconfirmed(acted, &self.seen, &self.watch.heard, changed);
            }
            if let Err(Receipt::Failed(why)) = self.watch.pause(end) {
                return unseen(why);
            }
        }
    }

    /// Notes what the app said since, which can be gone again by the end.
    fn note(&mut self, was: &View) {
        let old: HashSet<&str> = was.texts().collect();
        let new = self.told.texts().filter(|t| !old.contains(t) && !t.ends_with('…'));
        self.said.extend(new.map(|t| (self.at, t.to_owned())));
    }

    /// Reads the window for the answer once it is quiet. No list of ours is left open, also if it came up only now.
    pub(crate) fn finish(&mut self, was: &View) -> Result<(), Receipt> {
        self.settle(was).and_then(|()| self.look(Scope::Whole))?;
        self.unfolded = self.opened.iter().find(|of| self.seen.options(of.id).next().is_some()).cloned();
        if self.unfolded.is_some() { self.fold().and_then(|()| self.look(Scope::Whole)) } else { Ok(()) }
    }

    /// Waits until the window has stopped changing, and doesn't say it is busy. If the step has no state to show, also for
    /// something that can be its answer, as long as one can take.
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
            let before = self.before_last.as_ref();
            let due = self.due.is_some_and(|due| now < due)
                && before.is_some_and(|before| !receipt::can_answer(before, &self.told));
            if !loading && !due && (now >= calm || !something && self.seen.same(&last)) || now >= busy {
                return Ok(());
            }
        }
    }
}

/// How a step comes to its action, from the window as it is at that moment.
pub(crate) type Make<'m, 'a> = dyn Fn(&mut Run<'a>) -> Result<Action, Receipt> + 'm;
