//! What the hands know for the question in which window of an app a key may go. The rule itself is the engine's
//! [`Claim`]; here is only what Windows says.

use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex};

use engine::claims::{Claim, Cursor, ELSEWHERE, InUse, Own, UNTOLD};
use engine::hands::Moment;
use engine::view::Id;

use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow};

use crate::{No, apps, bar, clock, desk, ears, kinds, lock, quirks};

/// So many agents are kept. One whose claim is gone has to use something again.
const MOST: usize = 64;

/// How many tabs a window has, and which one is up. A browser still lists a tab for a moment that it has closed, and shows
/// another already.
pub(crate) type Tabs = (usize, Option<Id>);

/// In which window a step was, its tabs, and whether something is closed if it's gone: it isn't if that was only a list
/// that dropped down.
type Step = (isize, Tabs, bool);

#[derive(Default)]
pub(crate) struct Facts {
    /// The agent that did something last is at the end, with its claim and the window it used something in last.
    agents: Vec<(u64, Claim, Option<isize>)>,
    /// Whose step this is.
    pub(crate) whose: u64,
    /// The last step, and whose.
    step: Option<(u64, Step)>,
    /// Which tab was up in a browser's window when that agent used something there last, or in what belongs to it. Nothing if that wasn't
    /// told, as while a page asks.
    up: HashMap<(u64, isize), Option<Id>>,
    /// How many tabs its window had as the last step began, and when that was. Gone once a tab was found that it opened.
    opening: Option<(usize, Moment)>,
    /// The tabs of each window at the last look.
    tabs: HashMap<isize, Tabs>,
    /// Steps after which the window didn't tell its tabs. Until it does, or the agent uses something there again, it isn't known
    /// what is up in it: the answer to the page's question can have closed the agent's tab.
    waits: Vec<(u64, Step)>,
    /// When it was last looked which windows there are, in the system's milliseconds.
    looked: u64,
    /// Which windows there were then, unless Windows didn't say.
    open: Option<BTreeSet<u64>>,
    /// When it was last seen that a window wasn't there yet, of those that came since the first look.
    born: HashMap<u64, u64>,
}

/// When the person last pressed a key or a button in each window, in the system's milliseconds. While the front changes
/// nobody has it, and what they press can be for any: that is 0.
static THEIRS: LazyLock<Mutex<HashMap<u64, u64>>> = LazyLock::new(Mutex::default);

/// When each window last went out of sight, as its app said: it can be back before anybody looks.
static HIDDEN: LazyLock<Mutex<HashMap<u64, u64>>> = LazyLock::new(Mutex::default);

/// This one does so now.
pub(crate) fn hidden(window: isize) {
    let mut hidden = lock(&HIDDEN);
    hidden.retain(|w, _| desk::process_of(*w as isize) != 0);
    hidden.insert(window as u64, ears::tick());
}

/// They did it now.
pub(crate) fn person(window: Option<isize>) {
    let (mut theirs, open) = (lock(&THEIRS), desk::open());
    theirs.retain(|w, _| *w == 0 || open.as_ref().is_none_or(|o| o.contains(w)));
    theirs.insert(window.map_or(0, number), ears::tick());
}

/// Whether they did it after that, in this window or, without one, in the app. `born`: see [`Facts`].
fn used_after(pid: u32, window: Option<u64>, born: Option<u64>, since: Moment) -> bool {
    let since = ears::tick().saturating_sub(clock::now().since(since).as_millis() as u64);
    let Some(window) = window else { return ears::used_since(pid, since) };
    pressed(&lock(&THEIRS), window, born, since)
}

/// What nobody had counts for every window that was there.
fn pressed(theirs: &HashMap<u64, u64>, window: u64, born: Option<u64>, since: u64) -> bool {
    let since = since.max(born.unwrap_or(0));
    [window, 0].iter().any(|w| theirs.get(w).is_some_and(|at| *at >= since))
}

/// Whether a tab was closed, or another is up. A browser tells none at all while a page's question is open, so that can't be
/// known until it does. With its last tab the window goes too, and that is seen by itself.
fn another_tab((had, up): Tabs, (has, now): Tabs) -> bool {
    has > 0 && (has < had || has == had && now != up)
}

/// Whether the tab that is up in a browser is the one the agent used, if it used any there.
fn of_the_agent(used: Option<&Option<Id>>, (tabs, up): Tabs) -> Result<(), &'static str> {
    match used {
        _ if tabs == 0 => Err(bar::ASKS),
        Some(used) if used.is_none() || *used != up => Err(ELSEWHERE),
        // Nothing used there, and what is up isn't told or went a moment ago.
        None if up.is_none() => Err(bar::ASKS),
        _ => Ok(()),
    }
}

/// Whether a window is one of a browser with tabs: by the program's name, or as one built on Chromium has told a tab. Electron tells none.
fn has_tabs(listed: bool, chromium: bool, used: Option<&Option<Id>>, told: Tabs) -> bool {
    listed || chromium && (told.0 > 0 || used.is_some_and(Option::is_some))
}

/// The window that this one belongs to in the end.
fn outermost(window: isize) -> isize {
    std::iter::successors(Some(window), |w| owner(*w)).take(20).last().unwrap_or(window)
}

fn owner(window: isize) -> Option<isize> {
    // SAFETY: takes a handle; one that is gone has no owner.
    unsafe { GetWindow(desk::at(window), GW_OWNER) }.ok().map(|o| o.0 as isize)
}

/// This window, or the one that can't be used as long as this is there: a dialog's owner. One that leaves its owner
/// usable stands for itself, as the person can have a text in it while an agent works in the other.
pub(crate) fn number(window: isize) -> u64 {
    // SAFETY: takes a handle.
    let usable = |w: isize| unsafe { IsWindowEnabled(desk::at(w)) }.as_bool();
    std::iter::successors(Some(window), |w| owner(*w).filter(|o| !usable(*o)))
        .take(20)
        .last()
        .unwrap_or(window) as u64
}

/// Which window was the app's first at each read, with its title and the tab that was up. The agent was shown one of them, and the engine
/// knows which: it says when that read began.
#[derive(Default)]
pub(crate) struct Shown(Vec<(Moment, isize, String, Tabs)>);

impl Shown {
    pub(crate) fn read(&mut self, at: Moment, window: isize, tabs: Tabs) {
        let title = desk::title(window);
        // The engine reads many times in a call. Only what changed is kept.
        if self.0.last().is_none_or(|(_, w, was, had)| (*w, was, *had) != (window, &title, tabs)) {
            if self.0.len() >= MOST {
                self.0.remove(0);
            }
            self.0.push((at, window, title, tabs));
        }
    }

    /// Whether it was this one, and is as it was then.
    pub(crate) fn is_still(&self, at: Moment, window: isize, tabs: &HashMap<isize, Tabs>) -> bool {
        let shown = self.0.iter().rfind(|(read, ..)| *read <= at);
        let up = tabs.get(&window).copied().unwrap_or_default();
        shown.is_some_and(|(_, w, title, had)| *w == window && *had == up && *title == desk::title(window))
    }
}

impl Facts {
    /// The agent whose step this is. From its first one on, a window that is there already isn't its own before it uses
    /// something in it.
    fn mine(&mut self) -> Option<&mut (u64, Claim, Option<isize>)> {
        let new = || Some((self.whose, Claim::new(clock::now(), desk::open()?), None));
        let known = self.agents.iter().position(|a| a.0 == self.whose);
        let mine = known.map(|i| self.agents.remove(i)).or_else(new)?;
        if self.agents.len() >= MOST {
            self.agents.remove(0);
        }
        self.agents.push(mine);
        let last = self.agents.len() - 1;
        Some(&mut self.agents[last])
    }

    /// Before each step and each question: what became of the last step, and which windows are gone.
    pub(crate) fn look(&mut self, tabs: &HashMap<isize, Tabs>) {
        let (now, open) = (ears::tick(), desk::open());
        let was = std::mem::replace(&mut self.open, open.clone());
        let Some(open) = open else { return };
        // An app can keep a window it has closed, and show it again.
        let since = std::mem::replace(&mut self.looked, now);
        self.born.retain(|w, _| open.contains(w));
        if let Some(was) = was {
            self.born.extend(open.difference(&was).map(|w| (*w, since)));
        }
        let hid = |window: u64| lock(&HIDDEN).get(&window).is_some_and(|at| *at >= since);
        let stayed = |window: isize| desk::seen(window) && !hid(window as u64);
        let there = |window: isize| open.contains(&(window as u64)) && stayed(window);
        let told = |window| tabs.get(&window).copied().unwrap_or_default();
        let mut steps = std::mem::take(&mut self.waits);
        steps.extend(self.step.filter(|step| !steps.contains(step)));
        for (agent, (window, had, closes)) in &steps {
            if if there(*window) { another_tab(*had, told(*window)) } else { *closes } {
                self.ended(*agent, *window);
            }
        }
        steps.retain(|(_, (window, had, _))| had.0 > 0 && told(*window).0 == 0 && there(*window));
        self.waits = steps;
        for (_, claim, last) in &mut self.agents {
            claim.now(&open);
            open.iter().filter(|w| !stayed(**w as isize)).for_each(|w| claim.shut(*w));
            *last = last.filter(|w| there(*w));
        }
        // The tab that its step opened is the agent's too. One that comes after they touched anything can be theirs: a link in another
        // app opens here as well.
        if let Some(((agent, (window, ..)), (had, began))) = self.step.zip(self.opening)
            && had > 0
            && told(window).0 > had
        {
            self.opening = None;
            if ears::since_touched() > clock::now().since(began) + quirks::THEIRS {
                self.up.insert((agent, window), told(window).1);
            }
        }
        self.up.retain(|(_, w), _| open.contains(&(*w as u64)));
        self.tabs = tabs.clone();
        self.mine();
    }

    /// The app was asked to open something for the agent, and these windows were there before, if that is known.
    pub(crate) fn opens(&mut self, open: Option<BTreeSet<u64>>) {
        if let Some((mine, open)) = self.mine().zip(open) {
            mine.1.opens(open);
        }
    }

    /// The agent did something to a control in this window, whose number is from before: that can have closed it. Without a
    /// number it isn't known to be done, and can still have closed something.
    pub(crate) fn used(&mut self, number: Option<u64>, field: Option<Own>, began: Moment, step: Step) {
        self.others(Claim::another);
        if number.is_some()
            && let Some((_, claim, last)) = self.mine()
        {
            claim.used(number, field, began);
            *last = Some(step.0);
            self.waits.retain(|(_, (window, ..))| *window != step.0);
            // The button of a page's question is no sign of which tab is up.
            let of = outermost(step.0);
            let (tabs, up) =
                if of == step.0 { step.1 } else { self.tabs.get(&of).copied().unwrap_or_default() };
            let before = self.up.get(&(self.whose, of)).copied().flatten();
            self.up.insert((self.whose, of), if tabs > 0 { up } else { before });
        }
        self.opening = Some((step.1.0, began));
        self.step = Some((self.whose, step));
    }

    /// The agent whose step this is closed something in this window, or may have.
    pub(crate) fn closed(&mut self, window: isize) {
        self.ended(self.whose, window);
    }

    /// What is up in this window now is nothing of what the other agents used there.
    pub(crate) fn others_leave(&mut self, window: isize) {
        self.others(|claim| claim.shut(window as u64));
    }

    fn others(&mut self, does: impl Fn(&mut Claim)) {
        self.agents.iter_mut().filter(|a| a.0 != self.whose).for_each(|a| does(&mut a.1));
    }

    fn ended(&mut self, agent: u64, window: isize) {
        for (whose, claim, _) in &mut self.agents {
            if *whose == agent { claim.closed() } else { claim.shut(window as u64) }
        }
        self.step = None;
    }

    /// The window it used last, if that is still there.
    pub(crate) fn last(&self) -> Option<isize> {
        self.agents.iter().find(|a| a.0 == self.whose)?.2
    }

    /// A key or a command goes to this window now. One that is known to close something ends the claim, whatever becomes of it.
    /// `cursor`: the browser's own field that has the cursor, and whether this can bring it elsewhere.
    pub(crate) fn sent(&mut self, window: isize, tabs: Tabs, closes: bool, cursor: (Option<Own>, bool)) {
        self.others(Claim::another);
        if let Some((_, claim, _)) = self.mine() {
            claim.sends(number(window), cursor.0, cursor.1);
        }
        self.step = Some((self.whose, (window, tabs, true)));
        self.opening = Some((tabs.0, clock::now()));
        if closes {
            self.closed(window);
        }
    }

    /// Whether a key may go into this field of the browser's own.
    pub(crate) fn may_in(&mut self, field: Own) -> Result<(), No> {
        self.mine().map_or(Err(UNTOLD), |(_, claim, _)| claim.may_in(field)).map_err(No::Cannot)
    }

    /// Whether a key or a command may go to this window of an app. `shown`: see [`Claim::may_first`]. `cursor` takes time, so it is asked only
    /// where it matters.
    /// `still`: whether that tab is up now, as the last read is some time ago.
    pub(crate) fn may(
        &mut self,
        pid: u32,
        window: isize,
        shown: Option<Moment>,
        still: impl Fn(Id) -> bool,
        cursor: impl FnOnce() -> Cursor,
    ) -> Result<(), No> {
        // Windows leaves out those that aren't a desktop app's.
        let known = self.open.as_ref().is_some_and(|open| open.contains(&(window as u64)));
        if self.waits.iter().any(|(_, (w, ..))| *w == window) {
            return Err(No::Cannot(bar::ASKS));
        }
        // Whatever became of the steps: in a browser the tab that is up has to be told, and be the one the agent used. A bubble or a find bar
        // goes by the window it belongs to.
        let of = outermost(window);
        let (told, used) = (self.tabs.get(&of).copied().unwrap_or_default(), self.up.get(&(self.whose, of)));
        if has_tabs(apps::runs(pid, kinds::BROWSERS), bar::browser(of), used, told) {
            of_the_agent(used, (told.0, told.1.filter(|tab| still(*tab)))).map_err(No::Cannot)?;
        }
        let window = number(window);
        let born = self.born.get(&window).copied();
        let Some((_, claim, _)) = self.mine().filter(|_| known) else { return Err(No::Cannot(UNTOLD)) };
        let person = |window: Option<u64>, since| used_after(pid, window, born, since);
        if claim.may_first(InUse::Window(window), shown, person) {
            return Ok(());
        }
        let cursor = if claim.wants_cursor(window) { cursor() } else { Cursor::Unknown };
        claim.may(InUse::Window(window), cursor, person).map_err(No::Cannot)
    }
}

#[cfg(test)]
#[path = "../tests/unit/claim.rs"]
mod tests;
