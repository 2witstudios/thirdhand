//! What the hands know for the question in which window of an app a key may go. The rule itself is the engine's
//! [`Claim`]; here is only what Windows says.

use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex};

use engine::claims::{Claim, Cursor, ELSEWHERE, InUse, Own, UNTOLD};
use engine::hands::{Action, Answer, Moment};
use engine::view::{Id, Role};

use windows::Win32::UI::Accessibility::UIA_SelectionItemIsSelectedPropertyId;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow};

use crate::session::Session;
use crate::{No, apps, bar, clock, desk, ears, focus, kinds, lock, quirks, used};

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
    /// Whose step was the last, how many tabs its window had as it began, and when that was. No tabs once one was found that it opened.
    began: Option<(u64, usize, Moment)>,
    /// The tabs of each window at the last look.
    tabs: HashMap<isize, Tabs>,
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
    let Some(window) = window else { return used::since(pid, since) };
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
        _ => Ok(()),
    }
}

/// Whether a window is one of a browser with tabs: by the program's name, or as one built on Chromium has told a tab. Electron tells none.
fn has_tabs(listed: bool, chromium: bool, used: Option<&Option<Id>>, told: Tabs) -> bool {
    listed || chromium && (told.0 > 0 || used.is_some_and(Option::is_some))
}

/// The window that this one belongs to in the end.
fn outermost(window: isize, owner: impl Fn(isize) -> Option<isize>) -> isize {
    std::iter::successors(Some(window), |w| owner(*w)).take(20).last().unwrap_or(window)
}

pub(crate) fn owner(window: isize) -> Option<isize> {
    // SAFETY: takes a handle; one that is gone has no owner.
    unsafe { GetWindow(desk::at(window), GW_OWNER) }.ok().map(|o| o.0 as isize)
}

/// This window, or the one that can't be used as long as this is there: a dialog's owner. One that leaves its owner
/// usable stands for itself, as the person can have a text in it while an agent works in the other.
pub(crate) fn number(window: isize) -> u64 {
    // SAFETY: takes a handle.
    let usable = |w: isize| unsafe { IsWindowEnabled(desk::at(w)) }.as_bool();
    outermost(window, |w| owner(w).filter(|o| !usable(*o))) as u64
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
        if let Some((agent, (window, had, closes))) = self.step
            && if there(window) { another_tab(had, told(window)) } else { closes }
        {
            self.ended(agent, window);
        }
        for (_, claim, last) in &mut self.agents {
            claim.now(&open);
            open.iter().filter(|w| !stayed(**w as isize)).for_each(|w| claim.shut(*w));
            *last = last.filter(|w| there(*w));
        }
        // The tab that its step opened is the agent's too. One that comes after they touched anything can be theirs: a link in another
        // app opens here as well.
        if let Some(((agent, (window, ..)), (_, had, began))) = self.step.zip(self.began)
            && had > 0
            && told(window).0 > had
        {
            let alone = self.alone_since_its_step(agent);
            self.began = Some((agent, 0, began));
            if alone {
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
            // The button of a page's question is no sign of which tab is up.
            let of = outermost(step.0, owner);
            let (tabs, up) =
                if of == step.0 { step.1 } else { self.tabs.get(&of).copied().unwrap_or_default() };
            let before = self.up.get(&(self.whose, of)).copied().flatten();
            self.up.insert((self.whose, of), if tabs > 0 { up } else { before });
        }
        self.began = Some((self.whose, step.1.0, began));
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

    /// Whether the last step was this agent's, and the person touched nothing since it began, in any app.
    fn alone_since_its_step(&self, agent: u64) -> bool {
        let quiet = |began| ears::since_touched() > clock::now().since(began) + quirks::THEIRS;
        self.began.is_some_and(|(whose, _, began)| whose == agent && quiet(began))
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
        self.began = Some((self.whose, tabs.0, clock::now()));
        if closes {
            self.closed(window);
        }
    }

    /// Whether a key may go into this field of the browser's own.
    pub(crate) fn may_in(&mut self, field: Own) -> Result<(), No> {
        self.mine().map_or(Err(UNTOLD), |(_, claim, _)| claim.may_in(field)).map_err(No::Cannot)
    }

    /// Whether a key or a command may go to this window of an app. `cursor` takes time, so it is asked only where it matters.
    /// `theirs`: whether the person has it in front, and not over the window that was worked in. `still`: whether that tab is up now, as the
    /// last read is some time ago.
    pub(crate) fn may(
        &mut self,
        pid: u32,
        (window, theirs): (isize, bool),
        still: impl Fn(Id) -> bool,
        cursor: impl FnOnce() -> Cursor,
    ) -> Result<(), No> {
        // Windows leaves out those that aren't a desktop app's.
        let known = self.open.as_ref().is_some_and(|open| open.contains(&(window as u64)));
        // Whatever became of the steps: in a browser the tab that is up has to be told, and be the one the agent used. A bubble or a find bar
        // goes by the window it belongs to.
        let of = outermost(window, owner);
        let (told, used) = (self.tabs.get(&of).copied().unwrap_or_default(), self.up.get(&(self.whose, of)));
        if has_tabs(apps::runs(pid, kinds::BROWSERS), bar::browser(of), used, told) {
            of_the_agent(used, (told.0, told.1.filter(|tab| still(*tab)))).map_err(No::Cannot)?;
        }
        let window = number(window);
        let (born, alone) = (self.born.get(&window).copied(), self.alone_since_its_step(self.whose));
        let Some((_, claim, _)) = self.mine().filter(|_| known) else { return Err(No::Cannot(UNTOLD)) };
        // One that the agent never used can come from the person's click in another app: a file they open, a mail they write.
        if theirs && !alone && claim.wants_cursor(window) {
            return Err(No::Cannot(ELSEWHERE));
        }
        let cursor = if claim.wants_cursor(window) { cursor() } else { Cursor::Unknown };
        let person = |window: Option<u64>, since| used_after(pid, window, born, since);
        claim.may(InUse::Window(window), cursor, person).map_err(No::Cannot)
    }
}

impl Session {
    /// Whether a key or a menu's command may go to this window. Asked right before it goes, and of whatever has the front
    /// too: both work on what has the cursor. If the app doesn't say from behind where that is, that is asked in front.
    pub(crate) fn sure(&mut self, window: isize) -> Result<(), No> {
        self.sure_of(window, true)
    }

    /// The same for a menu's item. One that by its names touches no text and nothing chosen goes also while another window of the app has the
    /// front: nothing comes forward for it, and what it does is no matter of where the cursor is.
    pub(crate) fn sure_of_item(&mut self, window: isize) -> Result<(), No> {
        self.sure_of(window, !self.spares)
    }

    pub(crate) fn sure_of(&mut self, window: isize, by_the_front: bool) -> Result<(), No> {
        let (windows, tabs) = (self.windows(), self.tabs());
        let mut facts = std::mem::take(&mut self.facts);
        facts.look(&tabs);
        let (told, mut asks) = (self.in_front() || self.focus(&windows).is_some(), false);
        let cursor = |w| if told { self.cursor(&windows, w) } else { Cursor::Free };
        let still = |tab| {
            let now = self.nodes.get(&tab).and_then(|n| n.element.as_a_row().ok());
            now.is_some_and(|e| e.yes(UIA_SelectionItemIsSelectedPropertyId))
        };
        let elsewhere = focus::is_elsewhere(self.worked);
        let theirs = |w| elsewhere && desk::front() == Some(w);
        let mut may = |w| facts.may(self.pid, (w, theirs(w)), still, || (asks = !told, cursor(w)).1);
        let front = desk::front().filter(|w| by_the_front && *w != window && desk::owner(*w) == self.pid);
        let may = front.map_or(Ok(()), &mut may).and_then(|()| may(window));
        self.facts = facts;
        if asks { may.and(Err(No::Front)) } else { may }
    }

    /// The tabs of each window. A page's own aren't the window's. Of two that are selected nobody says which has the cursor.
    pub(crate) fn tabs(&self) -> HashMap<isize, Tabs> {
        let mut tabs = HashMap::new();
        for n in self.nodes.values().filter(|n| n.control.role == Role::Tab && !n.control.in_page()) {
            let (all, up): &mut (usize, Vec<Id>) = tabs.entry(desk::root(n.host)).or_default();
            *all += 1;
            up.extend(n.control.selected.then_some(n.control.id));
        }
        let one = |up: Vec<Id>| if let [one] = up[..] { Some(one) } else { None };
        tabs.into_iter().map(|(window, (all, up))| (window, (all, one(up)))).collect()
    }

    /// A key or a command goes to this window. `commands`: it can bring the cursor elsewhere.
    pub(crate) fn sent(&mut self, window: isize, closes: bool, cursor: Option<Own>, commands: bool) {
        let tabs = self.tabs().get(&window).copied().unwrap_or_default();
        self.facts.sent(window, tabs, closes, (cursor, commands));
    }
}

/// Does a step, and keeps what it says of the window it was done in. `tabs` and `began` are from before it.
pub(crate) fn told(
    s: &mut Session,
    action: &Action,
    tabs: &HashMap<isize, Tabs>,
    began: Moment,
    does: impl FnOnce(&mut Session) -> Result<Answer, No>,
) -> Result<Answer, No> {
    let window = action.control().and_then(|c| s.nodes.get(&c.id)).map(|n| desk::root(n.host));
    let window = window.map(|w| (w, number(w), desk::titled(w)));
    let (had, up) = window.and_then(|w| tabs.get(&w.0).copied()).unwrap_or_default();
    // A browser can say for a moment that a tab is still there and up which is closed already.
    let on_a_tab = had > 0
        && action
            .control()
            .filter(|c| !c.in_page())
            .and_then(|c| s.nodes.get(&c.id))
            .is_some_and(|n| n.element.on_a_tab());
    let field = bar::used(s, action);
    let done = does(s);
    if let Some((window, number, titled)) = window.filter(|_| !matches!(action, Action::Keys(..))) {
        let chosen = action.control().filter(|c| c.role == Role::Tab && !c.in_page()).map(|c| c.id);
        let did = done.is_ok_and(|a| a != Answer::Silent);
        s.facts.used(did.then_some(number), field, began, (window, (had, chosen.or(up)), titled));
        // Nor can it be told whether a click without an answer closed one.
        let unsure = had > 0 && matches!(action, Action::Press(_)) && done.is_ok_and(|a| a == Answer::Silent);
        if unsure || on_a_tab && done.is_ok() {
            s.facts.closed(window);
        } else if chosen.is_some_and(|c| Some(c) != up) {
            s.facts.others_leave(window);
        }
    }
    done
}

#[cfg(test)]
#[path = "../tests/unit/claim.rs"]
mod tests;
