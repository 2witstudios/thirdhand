//! A desktop that isn't real. It has its own clock, so a run that waits for minutes takes none, and it
//! can be told to misbehave in every way real ones have been seen to.

mod app;
pub mod apps;
mod files;
mod front;
mod journal;
mod keys;
mod mischief;
mod world;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub use app::{Does, FakeApp, Item, Known, Manner, Widget, w};
pub use files::Opens;
pub use journal::{Entry, Snapshot};
pub use keys::of_a_list;
pub use mischief::{Chance, Comes, Mischief, Twist};
pub use world::World;

use world::Says;

use crate::{
    Action, Answer, App, Attaches, Clipboard, Event, Hands, Holds, LONGEST_CALL, Menu, MenuItem, Moment,
    Permit, Person, Place, Scope, Trouble, View, What,
};

/// The run of the person's own app, which has no windows an agent could use.
pub const ELSEWHERE: u64 = 99;

/// The desktop. Look into it with [`Fake::world`].
#[derive(Debug, Default)]
pub struct Fake(Mutex<World>);

impl Fake {
    /// A desktop with these apps, the person in front of another one.
    pub fn new(apps: Vec<FakeApp>) -> Fake {
        let mut world = World::default();
        world.apps = apps;
        world.clipboard = Some(Clipboard { holds: Holds::Plain, count: 0 });
        world.front = Some(ELSEWHERE);
        Fake(Mutex::new(world))
    }

    /// The desktop itself, to set up or to see what really happened.
    pub fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets time go by, as it does while the person thinks.
    pub fn pass(&self, time: Duration) {
        self.world().pass(time);
    }
}

impl Hands for Fake {
    fn now(&self) -> Moment {
        let mut world = self.world();
        let thinks = Duration::from_millis(world.thinks);
        if !thinks.is_zero() {
            world.pass(thinks);
        }
        world.now
    }

    /// It begins in 1970.
    fn date(&self) -> u64 {
        self.uptime().unwrap_or_default().as_secs().saturating_add_signed(self.world().date)
    }

    fn uptime(&self) -> Option<Duration> {
        let world = self.world();
        Some(world.now.0 + world.slept)
    }

    fn shut(&self) -> Option<&'static str> {
        self.world().shut
    }

    fn apps(&self) -> Vec<App> {
        self.world().apps.iter().filter(|a| a.app.running).map(|a| a.app.clone()).collect()
    }

    fn find(&self, name: &str) -> Option<App> {
        let is = |a: &&FakeApp| {
            [&a.app.name, &a.app.key].iter().any(|n| n.eq_ignore_ascii_case(name))
                || a.app.run.to_string() == name
        };
        self.world().apps.iter().find(is).map(|a| a.app.clone())
    }

    fn read(&self, app: &App, _: Scope, until: Moment) -> Result<View, Trouble> {
        let mut world = self.world();
        world.reach(app.run, until)?;
        world.blind.map_or(Ok(()), |why| Err(Trouble::Cannot(why)))?;
        world.view(app.run).ok_or(Trouble::Gone)
    }

    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        let mut world = self.world();
        let now = world.now;
        world.menus.push(now);
        world.reach(app.run, until)?;
        let app = world.app(app.run).ok_or(Trouble::Gone)?;
        let mut found: Vec<MenuItem> = Vec::new();
        for item in &app.items {
            let hit = match which {
                Menu::Keys(chord) => (item.keys.as_ref() == Some(chord)).then_some(item.path.len()),
                Menu::Under(path) => {
                    (item.path.len() > path.len() && item.path.starts_with(path)).then_some(path.len() + 1)
                }
            };
            let Some(depth) = hit else { continue };
            let one = MenuItem { path: item.path[..depth].to_vec(), leads: depth < item.path.len() };
            if !found.contains(&one) {
                found.push(one);
            }
        }
        Ok(found)
    }

    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        self.world().act(permit, until)
    }

    fn clipboard(&self) -> Option<Clipboard> {
        self.world().clipboard
    }

    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.world().events(app.run, until)
    }

    fn awaits(&self, _: &App, page: &Place) {
        self.world().awaited.push(page.clone());
    }

    fn attaches(&self, path: &str) -> Attaches {
        let opens = self.world().apps.iter().find_map(|app| app.opens.clone().filter(|o| o.way.is_some()));
        if opens.as_ref().is_some_and(|opens| opens.hangs) {
            std::thread::sleep(Duration::from_secs(3));
        }
        opens.map_or(Attaches::No, |opens| opens.attaches(path))
    }

    fn person(&self) -> Person {
        let mut world = self.world();
        world.report();
        Person { front: world.record.front(), idle: world.idle() }
    }

    fn give_back(&self) {
        self.world().give_back();
    }
}

impl World {
    /// Asks an app something, which takes a moment.
    fn reach(&mut self, run: u64, until: Moment) -> Result<(), Trouble> {
        let (asked, moment) = (self.now, Duration::from_micros(500));
        self.reads += 1;
        let hung = self.hung_reads.contains(&self.reads);
        if hung {
            self.pass(until.since(self.now).min(LONGEST_CALL));
        }
        // One that wakes too late to answer by then hangs as well.
        if hung || !self.answers(run, until) || self.now + moment > until {
            self.pass_until(until, moment);
            self.waits.push((asked, self.now, true));
            return Err(Trouble::Hung);
        }
        self.pass(moment);
        self.waits.push((asked, self.now, false));
        Ok(())
    }

    /// Waits for an app that hangs, and no longer than until then. Whether it answers.
    fn answers(&mut self, run: u64, until: Moment) -> bool {
        while let Some(wakes) = self.app(run).map(|a| a.hangs).filter(|&t| t > self.now) {
            if self.now >= until {
                return false;
            }
            self.step_towards(wakes.min(until));
        }
        self.record.answered(run, self.now);
        true
    }

    /// Whether a permitted action still is what was judged.
    fn sound(&mut self, permit: &Permit) -> Result<(), Trouble> {
        let run = permit.app().run;
        let mum = self.is_mum(run);
        let app = self.app(run).ok_or(Trouble::Gone)?;
        let focus = app.focus.filter(|_| !mum);
        let showing = app.controls();
        let same = |c: &crate::Control| match showing.iter().find(|s| s.id == c.id) {
            None => Err(Trouble::Gone),
            Some(s) if (s.role, &s.label, &s.place) != (c.role, &c.label, &c.place) => Err(Trouble::Changed),
            Some(s) if s.secure && !c.secure => Err(Trouble::Changed),
            Some(s) if s.disabled => Err(Trouble::Disabled),
            Some(_) => Ok(()),
        };
        match permit.action() {
            Action::Pick { of, option } => same(of).and_then(|()| same(option)),
            Action::Keys(_, at) if at.as_ref().map(|c| c.id) != focus => Err(Trouble::Changed),
            Action::Keys(_, Some(at)) if showing.iter().any(|s| s.id == at.id && s.place != at.place) => {
                Err(Trouble::Changed)
            }
            Action::Menu(_) if showing.iter().any(|c| Some(c.id) == focus && c.secure) => {
                Err(Trouble::Changed)
            }
            Action::Menu(item) if !app.items.iter().any(|i| i.path == item.path) => Err(Trouble::Gone),
            Action::Fold(_) | Action::Keys(_, None) | Action::Menu(_) | Action::Start(_) | Action::Front => {
                Ok(())
            }
            action => action.control().map_or(Ok(()), same),
        }
    }

    /// Whether the app would ignore this from behind.
    fn shy(&mut self, permit: &Permit) -> bool {
        let Some(app) = self.app(permit.app().run) else { return false };
        match permit.action() {
            Action::Fold(_) => false,
            Action::Menu(item) => app.items.iter().any(|i| i.path == item.path && i.shy),
            Action::Keys(_, None) => app.mum.is_some(),
            action => {
                action.control().is_some_and(|c| app.widgets.iter().any(|w| w.control.id == c.id && w.shy))
            }
        }
    }

    fn grabs(&mut self, permit: &Permit) -> bool {
        let Action::Unfold(c) = permit.action() else { return false };
        self.app(permit.app().run).and_then(|a| a.find(c.id)).is_some_and(|w| w.grabs)
    }

    fn act(&mut self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        let run = permit.app().run;
        match permit.action() {
            Action::Front => return self.take_front(run, permit.ticket(), until),
            Action::Start(file) => {
                self.done_behind(&permit);
                self.start(run, file.clone());
                return Ok(Answer::Told);
            }
            _ => {}
        }
        let asked = self.now;
        self.pass_until(until, Duration::from_millis(1));
        self.acts += 1;
        if !self.answers(run, until) {
            return Err(Trouble::Hung);
        }
        let twist = self.twists.get(&self.acts).cloned();
        // Just as it is about to be used.
        if let Some(id) = permit.action().control().map(|c| c.id)
            && let Some(app) = self.app(run)
        {
            match &twist {
                Some(Twist::Swap(label)) => drop(app.find(id).map(|w| w.control.label.clone_from(label))),
                Some(Twist::Lead(address)) => app.lead(id, address),
                Some(Twist::Choose(path)) => {
                    app.choose(path);
                    return Err(Trouble::Changed);
                }
                _ => {}
            }
        }
        self.sound(&permit)?;
        let nowhere = matches!(permit.action(), Action::Keys(chord, None) if chord.puts());
        let since = self.asked.first().map(|at| self.now.since(*at));
        let button = permit.action().control().map(|c| c.id);
        let blind = self.app(run).zip(button).is_some_and(|(app, id)| app.blind(id, since));
        if nowhere || blind || self.shy(&permit) && !self.noticed_front(run) {
            return Err(Trouble::NeedsFront(permit));
        }
        if self.grabs(&permit) {
            let Some(at) = permit.paused() else { return Err(Trouble::NeedsPause(permit)) };
            if self.idle() < self.now.since(at) {
                return Err(Trouble::Changed);
            }
            permit
                .action()
                .control()
                .map(|c| c.id)
                .into_iter()
                .for_each(|list| self.grabbed(run, list, until));
        }
        self.done_behind(&permit);
        let mum = self.is_mum(run);
        let cursor = self.app(run).and_then(|a| a.focus);
        self.journal.push(Entry {
            cursor,
            said: cursor.is_some() && !mum,
            asked,
            at: self.now,
            run,
            ticket: permit.ticket(),
            agent: permit.agent(),
            by: permit.by().to_vec(),
            action: permit.action().clone(),
        });
        let (ticket, action) = (permit.ticket(), permit.action().clone());
        let app = self.app(run).ok_or(Trouble::Gone)?;
        if let Some(there) = app.shows(&action) {
            self.changed(run);
            return Ok(if there { Answer::Told } else { Answer::Promised });
        }
        let (lag, manner) = (Duration::from_millis(app.lag), app.manner);
        let once = twist == Some(Twist::Echo) && matches!(action, Action::Write(..) | Action::Set(..));
        let echo = action.control().and_then(|c| app.find(c.id)).filter(|w| w.echoes || once);
        if let Some(widget) = echo {
            match &action {
                Action::Write(_, text) => widget.control.value.clone_from(text),
                Action::Set(_, n) => widget.control.value = n.to_string(),
                Action::Pick { option, .. } => {
                    widget.control.value.clone_from(&option.label);
                    widget.open = false;
                }
                Action::Unfold(_) | Action::Fold(_) => widget.open = matches!(action, Action::Unfold(_)),
                _ => {}
            }
            self.changed(run);
            return Ok(Answer::Shown);
        }
        let says = if manner == Manner::Quiet { Says::Changed } else { Says::Handled };
        match twist {
            Some(Twist::Drop | Twist::Choose(_)) => {}
            Some(Twist::Hang { happens }) => {
                if happens {
                    self.later(lag, run, action, ticket, says);
                }
                self.pass_until(until, until.since(self.now));
                return Ok(Answer::Silent);
            }
            Some(Twist::Delay(ms)) => self.later(Duration::from_millis(ms), run, action, ticket, says),
            Some(Twist::Mute) => self.later(lag, run, action, ticket, Says::Nothing),
            Some(Twist::Revert(ms)) => {
                self.revert(lag + Duration::from_millis(ms), run, &action);
                self.later(lag, run, action, ticket, says);
            }
            Some(Twist::Swap(_) | Twist::Lead(_) | Twist::Echo) | None if manner == Manner::Handled => {
                self.later(Duration::ZERO, run, action, ticket, Says::Handled);
                let late = self.now + lag > until;
                self.pass_until(until, lag);
                // An app may be gone by the time it has answered.
                return Ok(match self.has_handled(ticket) {
                    _ if late => Answer::Silent,
                    true => Answer::Handled,
                    false => Answer::Told,
                });
            }
            Some(Twist::Swap(_) | Twist::Lead(_) | Twist::Echo) | None => {
                self.later(lag, run, action, ticket, says)
            }
        }
        Ok(if manner == Manner::Quiet { Answer::Told } else { Answer::Promised })
    }

    /// What happened in an app until then, or up to the first thing that did.
    fn events(&mut self, run: u64, until: Moment) -> Vec<Event> {
        loop {
            self.overhear();
            let (now, all) = (self.now, std::mem::take(&mut self.outbox));
            let (due, rest): (Vec<_>, Vec<_>) =
                all.into_iter().partition(|(r, due, _)| *r == run && *due <= now);
            self.outbox = rest;
            if !due.is_empty() || self.now >= until {
                return due.into_iter().map(|(.., e)| e).collect();
            }
            self.step_towards(until);
        }
    }

    fn changed(&mut self, run: u64) {
        self.tell(run, What::Changed);
    }
}
