//! Time, the front, and what apps do with what they were told.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::Duration;

use super::app::{Does, FakeApp, Known};
use super::journal::{Entry, Snapshot};
use super::keys::Held;
use super::mischief::Twist;
use crate::{Action, Chord, Clipboard, Event, FrontRecord, Id, Moment, Place, Role, Ticket, View, What};

/// What an app says aloud when it does something.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Says {
    Nothing,
    Changed,
    Handled,
}

/// Work an app has yet to do.
#[derive(Clone, Debug)]
pub(super) enum Work {
    Told(Action, Ticket, Says),
    Does(Does),
    PutBack(Id, Known),
    /// Comes forward, as it was asked to.
    Comes,
    Close(Id),
    /// A list has its options again.
    Loaded(Id),
}

/// Everything there is.
#[derive(Debug, Default)]
#[allow(missing_docs)]
pub struct World {
    pub now: Moment,
    /// How long the computer slept, while that clock stood still.
    pub slept: Duration,
    /// How many seconds somebody set the clock on the wall forward.
    pub date: i64,
    pub apps: Vec<FakeApp>,
    pub clipboard: Option<Clipboard>,
    /// The app that really is in front, whatever is known of it. None for a locked screen.
    pub front: Option<u64>,
    /// Whether no app is in front because the system asks the person something.
    pub asks: bool,
    /// The app that the system puts in front when the one there ends. The person's, unless another is named.
    pub next: Option<u64>,
    /// When the person last clicked. What `busy` says is only typing.
    pub clicked: Option<Moment>,
    /// Milliseconds after which the system reports who has come to the front.
    pub late_reports: u64,
    /// How often the system doesn't do it when the front is to go back.
    pub clings: usize,
    /// Whether apps that are asked to come forward stay where they are, and nobody says so.
    pub refuses: bool,
    /// The app that the person is in with another window than the one an agent works in.
    pub elsewhere_in: Option<u64>,
    /// Whether asking for that window back is a change of desktop, in which reports may be missed.
    pub spaces: bool,
    pub(super) record: FrontRecord,
    /// Who came to the front and when, as far as the system hasn't said so yet.
    pub(super) changes: VecDeque<(Option<u64>, Moment)>,
    /// When the person has their hands on the keyboard, from and to.
    pub busy: Vec<(Moment, Moment)>,
    /// They press one so many milliseconds after something of ours got the keyboard for the first time, and it is known
    /// that much later.
    pub key: Option<(u64, u64)>,
    pub(super) key_late: u64,
    pub(super) held: Option<Held>,
    /// When a list of ours took the keyboard.
    pub grabs: Vec<Moment>,
    /// When it was heard that a key of theirs may have gone to an app of ours.
    pub keyed: Vec<Moment>,
    /// How the nth action goes wrong, counted from 1.
    pub twists: HashMap<usize, Twist>,
    /// Which reads get no answer, counted from 1.
    pub hung_reads: HashSet<usize>,
    /// Why nothing can be asked or done, as on a locked computer.
    pub shut: Option<&'static str>,
    /// Why no window can be read, if none can.
    pub blind: Option<&'static str>,
    /// What an app does as it comes forward.
    pub coming: Vec<Does>,
    /// How often an app did something as it came forward.
    pub met: usize,
    /// When each read began and ended, and whether it got no answer.
    pub waits: Vec<(Moment, Moment, bool)>,
    /// Milliseconds by which the nth event comes late, so that they arrive out of order.
    pub late: HashMap<usize, u64>,
    /// Milliseconds an app takes to come forward.
    pub sluggish: u64,
    /// Milliseconds an app hangs once it is asked to.
    pub dozes: u64,
    /// Milliseconds the engine thinks before it asks what time it is.
    pub thinks: u64,
    pub acts: usize,
    pub reads: usize,
    /// The pages that are to bring a window for files.
    pub awaited: Vec<Place>,
    /// When a menu was read. Some have to be opened for it.
    pub menus: Vec<Moment>,
    /// What was done, by whose leave.
    pub journal: Vec<Entry>,
    /// What was true whenever a window was read.
    pub history: Vec<Snapshot>,
    /// What apps said they handled, and when they did.
    pub handled: Vec<(Moment, Ticket)>,
    /// Every borrowing of the front: when, and for how long.
    pub borrowed: Vec<(Moment, Duration)>,
    /// When an app was asked to come forward. One that hangs comes later than that.
    pub asked: Vec<Moment>,
    /// Since when the front is borrowed, and by which app.
    pub(super) lent: Option<(Moment, u64)>,
    /// Everyone who was in front, and since when.
    pub fronts: Vec<(Moment, Option<u64>)>,
    /// When the app in front came there.
    pub came: Moment,
    /// For which app, when it is known, and what.
    pub(super) outbox: Vec<(u64, Moment, Event)>,
    events: usize,
    work: BTreeMap<(Moment, usize), (u64, Work)>,
    works: usize,
}

/// A pop-up shows its new value this long before its list has closed.
const CLOSES: Duration = Duration::from_millis(180);

impl World {
    /// The app with this run, if it is running.
    pub fn app(&mut self, run: u64) -> Option<&mut FakeApp> {
        self.apps.iter_mut().find(|a| a.app.run == run && a.app.running)
    }

    /// Has an app do something by itself, this long from now.
    pub fn by_itself(&mut self, run: u64, after: Duration, does: Does) {
        self.put(after, run, Work::Does(does));
    }

    pub(super) fn view(&mut self, run: u64) -> Option<View> {
        let (now, mum) = (self.now, self.is_mum(run));
        let app = self.app(run)?;
        let controls = app.controls();
        let shows = |id: &Id| controls.iter().any(|c| c.id == *id);
        // Somewhere, though not here: an id that nothing has.
        let focus = app.focus.map(|f| if shows(&f) { f } else { Id(u64::MAX) });
        let default = app.default.filter(shows);
        let knows = app.widgets.iter().map(|w| (w.control.id, w.knows.clone())).collect();
        let (files, cut, loading) = (app.files.clone(), app.cut, now < app.loads);
        let (file_windows, pageless, instead) = (app.file_windows(), app.pageless.clone(), app.instead);
        let withheld = app.withheld.iter().map(|(n, why)| (app.id(*n), *why)).collect();
        self.history.push(Snapshot {
            at: now,
            run,
            controls: controls.clone(),
            knows,
            focus,
            said: focus.is_some() && !mum,
            files: files.clone(),
            loading,
        });
        let mut shown = controls;
        // Even the platform never sees what a password field holds.
        shown.iter_mut().filter(|c| c.secure).for_each(|c| c.value.clear());
        let focus = focus.filter(|_| !mum);
        Some(View {
            at: now,
            controls: shown,
            focus,
            default,
            files,
            file_windows,
            withheld,
            cut,
            loading,
            pageless,
            instead,
        })
    }

    pub(super) fn put(&mut self, after: Duration, run: u64, work: Work) {
        self.works += 1;
        self.work.insert((self.now + after, self.works), (run, work));
    }

    pub(super) fn later(&mut self, after: Duration, run: u64, action: Action, ticket: Ticket, says: Says) {
        self.put(after, run, Work::Told(action, ticket, says));
    }

    pub(super) fn comes_later(&mut self, run: u64) {
        self.put(Duration::ZERO, run, Work::Comes);
    }

    pub(super) fn revert(&mut self, after: Duration, run: u64, action: &Action) {
        let id = action.control().map(|c| c.id);
        let was = id.and_then(|id| self.app(run)?.find(id).map(|w| (id, w.knows.clone())));
        if let Some((id, knows)) = was {
            self.put(after, run, Work::PutBack(id, knows));
        }
    }

    pub(super) fn has_handled(&self, ticket: Ticket) -> bool {
        self.handled.iter().any(|(_, t)| *t == ticket)
    }

    /// Lets time go by, with everything that happens in it.
    pub(super) fn pass(&mut self, time: Duration) {
        let until = self.now + time;
        while self.now < until {
            self.step_towards(until);
        }
        self.work_off();
    }

    /// The same, and no further than until then.
    pub(super) fn pass_until(&mut self, until: Moment, time: Duration) {
        self.pass(time.min(until.since(self.now)));
    }

    /// Goes on to the next thing that happens, or until then.
    pub(super) fn step_towards(&mut self, until: Moment) {
        let work = self.work.keys().next().map(|(at, _)| *at);
        let event = self.outbox.iter().map(|(_, due, _)| *due).filter(|at| *at > self.now).min();
        let late = Duration::from_millis(self.late_reports);
        let report = self.changes.front().map(|(_, at)| *at + late).filter(|at| *at > self.now);
        let next = [work, event, report].into_iter().flatten().min().unwrap_or(until);
        self.now = next.clamp(self.now, until);
        self.work_off();
        self.report();
    }

    fn work_off(&mut self) {
        while let Some(first) = self.work.first_entry().filter(|w| w.key().0 <= self.now) {
            let nth = first.key().1;
            let (run, work) = first.remove();
            // An app that hangs gets to it afterwards, in the same order.
            match self.app(run).map(|a| a.hangs).filter(|&t| t > self.now) {
                Some(wakes) => drop(self.work.insert((wakes, nth), (run, work))),
                None => self.carry_out(run, work),
            }
        }
    }

    pub(super) fn tell(&mut self, run: u64, what: What) {
        self.events += 1;
        let late = Duration::from_millis(self.late.get(&self.events).copied().unwrap_or(0));
        let at = self.now + late;
        self.outbox.push((run, at, Event { at, what }));
    }

    fn carry_out(&mut self, run: u64, work: Work) {
        if self.app(run).is_none() {
            return;
        }
        match work {
            Work::Does(does) => {
                self.does(run, &does);
                self.tell(run, What::Changed);
            }
            Work::Comes if self.front == Some(run) => {}
            Work::Comes => self.comes(run),
            Work::PutBack(id, knows) => {
                if let Some(w) = self.app(run).and_then(|a| a.find(id)) {
                    (w.control.value, w.control.tick, w.control.selected) =
                        (knows.value.clone(), knows.tick, knows.selected);
                    w.knows = knows;
                }
                self.tell(run, What::Changed);
            }
            Work::Loaded(id) => self.loaded(run, id),
            Work::Close(id) => {
                if let Some(w) = self.app(run).and_then(|a| a.find(id)) {
                    w.open = false;
                }
                self.tell(run, What::Changed);
            }
            Work::Told(action, ticket, says) => {
                if self.told(run, &action) {
                    self.handled.push((self.now, ticket));
                    if says == Says::Handled {
                        self.tell(run, What::Handled(ticket));
                    }
                }
                if says != Says::Nothing {
                    self.tell(run, What::Changed);
                }
            }
        }
    }

    /// The app hears of an action. False if it has no use for it, such as a button that has gone.
    fn told(&mut self, run: u64, action: &Action) -> bool {
        let Some(app) = self.app(run) else { return false };
        let id = action.control().map(|c| c.id);
        let shows = |app: &FakeApp, id: Id| app.controls().iter().any(|c| c.id == id && !c.disabled);
        if let Some(id) = id.filter(|_| !matches!(action, Action::Keys(..)))
            && !shows(app, id)
        {
            return false;
        }
        match action {
            Action::Press(c) | Action::Open(c) => {
                app.flip(c.id);
                self.use_it(run, c.id);
            }
            Action::Focus(c) => app.focus = Some(c.id),
            Action::Write(c, text) => {
                app.focus = Some(c.id);
                app.hear(c.id, text);
                self.use_it(run, c.id);
            }
            Action::Set(c, n) => {
                app.hear(c.id, &n.to_string());
                self.use_it(run, c.id);
            }
            Action::Unfold(c) => {
                if let Some(w) = app.find(c.id) {
                    w.open = true;
                }
            }
            Action::Fold(c) => self.shut(run, c.id),
            Action::Pick { of, option } => {
                // Swallowed by a list that is closing.
                let closing = self.work.values().any(|(_, w)| matches!(w, Work::Close(id) if *id == of.id));
                let Some(app) = self.app(run) else { return false };
                if closing || !app.find(of.id).is_some_and(|w| w.open && w.options.contains(&option.label)) {
                    return false;
                }
                if of.role != Role::MenuButton {
                    app.hear(of.id, &option.label);
                }
                self.put(CLOSES, run, Work::Close(of.id));
                self.use_it(run, of.id);
            }
            Action::Menu(item) => {
                let does = app.items.iter().find(|i| i.path == item.path).map(|i| i.does.clone());
                does.into_iter().flatten().for_each(|d| self.does(run, &d));
            }
            Action::Keys(chord, _) => return self.key(run, chord),
            Action::Start(_) | Action::Front => {}
        }
        true
    }

    fn key(&mut self, run: u64, chord: &Chord) -> bool {
        let Some(app) = self.app(run) else { return false };
        let focus = app
            .focus
            .and_then(|f| app.find(f))
            .map(|w| (w.control.id, w.control.role, w.knows.value.clone()));
        let default = app.default;
        match (chord.key.as_str(), focus) {
            ("return" | "space", Some((id, Role::Button, _))) => self.use_it(run, id),
            ("return", _) => match default {
                Some(id) => self.use_it(run, id),
                None => return false,
            },
            ("backspace" | "delete", Some((id, role, value))) if role.writes() => {
                let mut value = value;
                value.pop();
                app.hear(id, &value);
            }
            (key, Some((id, role, value)))
                if role.writes() && key.chars().count() == 1 && !chord.commands() =>
            {
                app.hear(id, &(value + key));
            }
            _ => return false,
        }
        true
    }

    fn use_it(&mut self, run: u64, id: Id) {
        let does = self.app(run).and_then(|a| a.find(id)).map(|w| w.does.clone());
        does.into_iter().flatten().for_each(|d| self.does(run, &d));
    }

    fn does(&mut self, run: u64, does: &Does) {
        let now = self.now;
        let Some(app) = self.app(run) else { return };
        for rest in app.undergo(does, now) {
            match rest {
                Does::Later(ms, what) => self.put(Duration::from_millis(ms), run, Work::Does(*what)),
                Does::ComeForward if self.front == Some(run) => {}
                Does::ComeForward => (self.front, self.came) = (Some(run), self.now),
                Does::Heard(what) => self.tell(run, what),
                Does::Copy(holds) => {
                    let count = self.clipboard.map_or(0, |was| was.count + 1);
                    self.clipboard = Some(Clipboard { holds, count });
                }
                other => self.does(run, &other),
            }
        }
        if matches!(does, Does::Quit) {
            self.ends(run);
            self.tell(run, What::Quit);
        }
    }
}
