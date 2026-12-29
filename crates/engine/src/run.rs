//! One list of steps in one app: what every step goes through, whatever it does.
//!
//! find → judge → do → see. `steps` says what each kind of step does on that way.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};

use crate::clipboard::{look, pasted};
use crate::done_on::{sites, went};
use crate::engine::CHANGED;
use crate::filled::{Filled, gone};
use crate::find::Refs;
use crate::front::OneFront;
use crate::guard::{Case, Guard, No, Permit, Question, Verdict, Yes};
use crate::hands::{Action, Moment, Scope};
use crate::place::Site;
use crate::receipt::{self, Evidence, Reason, Receipt, failed};
use crate::step::Step;
use crate::table::Table;
use crate::told::Told;
use crate::view::{Control, Id, View};
use crate::watch::{Acted, Seen, Undone, Watch};
use crate::{halt::Going, handing};

/// Before a question whose first yes no longer counts.
const AGAIN: &str = "Something changed since your yes, so once more: ";
const MOVED: &str = "The page went to another website meanwhile, so this wasn't done.";
const ELSEWHERE: &str = "The cursor is on another website, or it can't be told on which, so this wasn't done. Click or type in the control itself instead of pressing keys.";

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
    /// A list we opened of which nothing has shown yet, so that nothing tells whether it is open.
    pub(crate) unshown: Option<Id>,
    /// What the step means its control by.
    pub(crate) target: String,
    /// Where the cursor was when this step was judged in front. Some apps don't say it from behind.
    pub(crate) cursor: Cell<Option<Id>>,
    /// Every control whose options we asked for, and in which step. A press that got no answer can still be done, long after another was.
    pub(crate) opened: BTreeMap<Id, (usize, Control)>,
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
        table.shown = Refs::of(refs, table).began(&told, &seen);
        // What has changed since the last call, the person did.
        refs.borrow_mut().held.begins();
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
            unshown: None,
            target: String::new(),
            cursor: Cell::default(),
            opened: BTreeMap::new(),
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
            (self.at, self.table.step) = (i + 1, i + 1);
            self.target.clone_from(&step.target);
            (self.marked, self.on, self.due) = (step.risky, None, None);
            (self.cursor, self.table.chord) = (Cell::default(), None);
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
        self.unshown = self.unshown.filter(|of| self.seen.options(*of).next().is_none());
        self.watch.unfolding.seen(&self.seen);
        self.told = Told::of(&self.seen, &self.watch.app, self.table);
        self.table.read(&self.told);
        self.refs.borrow_mut().learn(&self.told, &self.seen);
        self.refs.borrow_mut().held.notice(&self.watch.app, &self.seen);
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
                found => return found.map_err(|m| Receipt::from(m).because(self.seen.undrawn())),
            }
        }
    }

    /// Leave to do what `make` comes to, which is asked again whenever time has passed: first for being where it is
    /// done, then for the step. What the person said, and whether they were asked again, holds for all its tries.
    fn permit(&mut self, make: &Make<'_, 'a>, said: &mut (Option<Yes>, bool)) -> Result<Permit, Receipt> {
        let (yes, again) = said;
        loop {
            let mut action = self.ready(make)?;
            if yes.is_none() && self.page_missing(&action)? {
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
            // An open list would have the person's keys for as long as they think. In a slow app it can come up again meanwhile.
            let unfolded = self.unfolded.clone().filter(|of| self.unshown != Some(of.id));
            self.fold()?;
            *yes = Some(self.ask(question).inspect_err(|_| self.unfolded.clone_from(&unfolded))?);
            // People take their time, and windows change.
            self.look(Scope::Visible)?;
            if let Some(of) = unfolded {
                self.unfold(&of)?;
                self.unfolded = Some(of);
            }
        }
    }

    /// The action, if it is where the step was to be done: never on another website, whoever would allow it there.
    pub(crate) fn make(&mut self, make: &Make<'_, 'a>) -> Result<Action, Receipt> {
        let mut action = make(self)?;
        self.seen.recall(self.cursor.get());
        self.seen.aim(&mut action);
        // Which website it is will be told by the page that comes, and the step is judged by it then.
        if self.page_missing(&action)? && self.on.is_none() {
            return Ok(action);
        }
        let now = sites(&self.watch.app, &action, &self.seen);
        let first = self.on.get_or_insert_with(|| now.clone());
        if now.iter().any(|site| !first.contains(site)) {
            return Err(failed(if self.cursor.get().is_none() { MOVED } else { ELSEWHERE }));
        }
        Ok(action)
    }

    /// Asks the person, and goes by what they said for the rest of the call.
    pub(crate) fn ask(&mut self, question: Box<Question>) -> Result<Yes, Receipt> {
        self.watch.go_on()?;
        // The question says all there is to say, which can be more than the agent may hear.
        let seen = vec![format!("asked: {}", handing::heard(&question.what, self.told.whole))];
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
        let one = self.told.withheld.iter().map(|w| &w.place).find(|page| page.pages().len() == 1);
        let Some(page) = one.filter(|page| self.told.can_ask(page)).cloned() else { return Ok(false) };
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
        let gone = gone(&self.set, &self.refs.borrow().held.all, &self.seen);
        self.table.strange.set(self.refs.borrow().strange(&self.seen));
        self.table.kept.set(self.refs.borrow().held.keeps(&action));
        self.table.pastes.set(look(self.watch.hands, self.table, &self.watch.app, &action, &self.seen));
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
            self.refs.borrow_mut().held.acts(&self.watch.app, &permit, &self.seen, self.at);
            let noted = self.table.noted();
            self.table.note(self.at, permit.by(), true);
            let done = if self.only_in_front(permit.action()) {
                Err(Undone::Needs { permit, front: true })
            } else {
                self.watch.act(permit, &self.seen)
            };
            let mut done = done.inspect_err(|_| self.table.take_back(noted));
            // What takes the keyboard for a moment can still turn out to need the front.
            while let Err(Undone::Needs { permit, front }) = done {
                done = self.later(permit, make, front);
            }
            self.opened.extend(self.watch.unfolding.last.take().map(|of| (of.id, (self.at, of))));
            match done {
                Ok(acted) => return Ok(self.refs.borrow_mut().uses(acted)),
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
        handing::typed(self.table, &acted);
        self.before_last = Some(Told::of(&acted.before, &self.watch.app, self.table));
        self.due = receipt::shows_elsewhere(&acted).then_some(acted.done + self.watch.limits.prove);
        if acted.action.commits() && !acted.goes.is_empty() {
            // It can be more than the agent may hear.
            let whole = self.before_last.as_ref().is_some_and(|told| told.whole);
            let goes = if whole { acted.goes.as_str() } else { "more than you may see" };
            self.noted.push((self.at, format!("what may have gone along: {goes}")));
        }
        let receipt = pasted(self.watch.hands, &acted, self.see(&acted));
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
            let (lost, heard) = (went(&acted.action, &self.seen), &self.watch.heard);
            if let Some(evidence) = Evidence::find(acted, &self.seen, heard, changed && lost.is_none()) {
                return Receipt::Confirmed(evidence);
            }
            // With no hope of proof, still see what comes of it. What has a state to show is as asked then.
            let hopes = receipt::may_come(acted, &self.seen, heard);
            if self.watch.now() >= end || !hopes && (changed || !receipt::by_word(acted)) {
                return receipt::unconfirmed(acted, &self.seen, heard, changed).because(lost);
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

    /// Waits until the window has stopped changing, and doesn't say it is busy. If the step has no state to show, also for
    /// something that can be its answer, as long as one can take.
    pub(crate) fn settle(&mut self, was: &View) -> Result<(), Receipt> {
        let began: Moment = self.watch.now();
        let (calm, busy) = (began + self.watch.limits.settle, began + self.watch.limits.busy);
        loop {
            let last = self.seen.clone();
            let something = self.watch.pause(self.watch.now() + self.watch.limits.quiet)?;
            self.look(Scope::Visible)?;
            // "Loading…": the app says it isn't done, or its browser does. It can say so of two things in the same words.
            let times = |view: &View, text: &str| view.texts().filter(|t| *t == text).count();
            let more = |t: &str| t.ends_with('…') && times(&self.told, t) > times(was, t);
            let loading = self.told.loading && !was.loading || self.told.texts().any(more);
            let now = self.watch.now();
            let due = self.due.is_some_and(|due| now < due)
                && self.before_last.as_ref().is_some_and(|before| !receipt::can_answer(before, &self.told));
            if !loading && !due && (now >= calm || !something && self.seen.same(&last)) || now >= busy {
                return Ok(());
            }
        }
    }
}

/// How a step comes to its action, from the window as it is at that moment.
pub(crate) type Make<'m, 'a> = dyn Fn(&mut Run<'a>) -> Result<Action, Receipt> + 'm;
