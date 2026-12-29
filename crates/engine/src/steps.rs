//! What each kind of step does.

use std::collections::BTreeSet;
use std::time::Duration;

use crate::chord::Chord;
use crate::find;
use crate::front::THERE;
use crate::guard::Verdict;
use crate::hands::{Action, Menu, MenuItem, Scope};
use crate::names;
use crate::receipt::{Evidence, Reason, Receipt, failed, number};
use crate::run::Run;
use crate::step::{Step, Verb};
use crate::text::plain;
use crate::told::names_pages;
use crate::view::{Control, Id, Role, View};
use crate::watch::Acted;

/// What is said of a list that was opened: that it is there still, or that it can't be told.
const LISTS: [&str; 2] = [" Its list of options stays open.", " Its list of options may still be open."];

impl<'a> Run<'a> {
    /// Carries out one step. An error is a receipt too: the step ended before it did anything.
    pub(crate) fn step(&mut self, step: &Step) -> Result<Receipt, Receipt> {
        self.call.person.settled();
        self.watch.go_on()?;
        self.look(Scope::Visible)?;
        self.fold_unless(step)?;
        let target = step.target.as_str();
        match &step.verb {
            Verb::Click => self.click(target),
            Verb::Open => self.do_and_see(&|run| Ok(Action::Open(run.usable(target)?))),
            Verb::Type(text) => self.fill(target, text),
            Verb::Choose(option) => {
                let of = self.find(target)?;
                if self.gives(&of, option) {
                    return self.give(&of, option);
                }
                let of = self.able(of)?;
                self.pick(&of, option)
            }
            Verb::Menu(path) => self.do_and_see(&|run| Ok(Action::Menu(run.menu_item(path)?))),
            Verb::Press(chord) => self.do_and_see(&|run| run.keys(chord)),
            Verb::Wait(limit) => self.wait(target, *limit),
            Verb::Front => self.front(),
        }
    }

    /// The control a step means, if it can be used as far as the agent may know: whether a page that it can't see has
    /// what it looks for shows in a browser's buttons.
    fn usable(&mut self, target: &str) -> Result<Control, Receipt> {
        let c = self.find(target)?;
        self.able(c)
    }

    pub(crate) fn able(&self, c: Control) -> Result<Control, Receipt> {
        // Where the person is, the front can't be lent to a button that has to see its file there. That is said only to
        // whom the guard would let press it, or ask.
        let app = &self.watch.app;
        let asleep = self.opens(c.id).filter(|w| w.asleep);
        let theirs = self.watch.person().front.theirs == Some(app.run);
        if asleep.is_some_and(|w| theirs && self.hears(w, &c)) {
            return Err(failed(THERE));
        }
        // The guard says why, and to whom.
        let why = self.seen.withheld.iter().any(|(id, _)| *id == c.id);
        let disabled = !why && self.told.get(c.id).is_some_and(|c| c.disabled);
        if disabled { Err(failed(DISABLED)) } else { Ok(c) }
    }

    fn click(&mut self, target: &str) -> Result<Receipt, Receipt> {
        let before = self.seen.clone();
        let receipt = self.do_and_see(&|run| {
            let c = run.usable(target)?;
            Ok(match (c.role, c.of) {
                // One of the options we are showing.
                (_, Some(of)) => match run.seen.get(of).cloned() {
                    Some(of) => Action::Pick { of, option: c },
                    None => Action::Press(c),
                },
                (role, _) if role.writes() => Action::Focus(c),
                (role, _) if role.unfolds() => Action::Unfold(c),
                _ => Action::Press(c),
            })
        });
        // Left showing for the next step; closed at the end if that doesn't use it. Not one that was open already.
        let ours = |of: &Id| self.opened.contains_key(of) || before.options(*of).next().is_none();
        let showing = self.seen.controls.iter().filter_map(|c| c.of).find(ours);
        let showing = showing.and_then(|of| self.seen.get(of)).cloned();
        // Its options may be loading still, also if the click got no answer.
        let shut = |of: &Control| self.seen.options(of.id).next().is_none();
        let late = self.opened.values().find(|(at, of)| *at == self.at && shut(of)).map(|(_, of)| of.clone());
        let mut late = late.or(self.unfolded.take().filter(|of| self.unshown == Some(of.id)));
        // In a page it can be a menu or a panel that calls itself that, and is there for the next step.
        if late.take_if(|of| of.in_page() || of.role != Role::Popup).is_some()
            && !self.told.controls.iter().any(|c| c.role.acts() && before.get(c.id).is_none())
        {
            self.more.push((self.at, LISTS[1]));
        }
        self.unshown = late.as_ref().map(|of| of.id);
        self.unfolded = late.or(showing);
        let _ = self.unfolded.is_none().then(|| self.fold());
        receipt
    }

    fn fill(&mut self, target: &str, text: &str) -> Result<Receipt, Receipt> {
        self.do_and_see(&|run| {
            let c = run.usable(target)?;
            if c.role.counts() {
                return number(text).map(|n| Action::Set(c, n)).ok_or_else(|| failed("It takes a number."));
            }
            if !c.role.writes() {
                return Err(failed("It takes no text."));
            }
            if c.role != Role::Area && text.contains(['\n', '\r']) {
                return Err(failed("It takes one line. A line break in it could send it off."));
            }
            Ok(Action::Write(c, text.to_owned()))
        })
    }

    /// Shows the options, picks one, and leaves none showing.
    pub(crate) fn pick(&mut self, of: &Control, asked: &str) -> Result<Receipt, Receipt> {
        if !of.role.unfolds() && of.role != Role::Combo {
            return Err(failed("It has no options to choose from."));
        }
        if self.seen.options(of.id).next().is_none() {
            self.unfold(of)?;
        }
        self.unfolded = Some(of.clone());
        let picked = self.do_and_see(&|run| {
            let options: Vec<&Control> = run.told.options(of.id).collect();
            let option = find::option(asked, &options, |name| !names::risks(name).is_empty());
            match option.and_then(|o| run.seen.get(o.id)) {
                Some(_) if option.is_some_and(|o| o.disabled) => Err(failed(DISABLED)),
                Some(option) => Ok(Action::Pick { of: of.clone(), option: option.clone() }),
                None => {
                    let told = run.told.options(of.id);
                    let names = told.filter(|o| !o.label.is_empty()).map(Control::line).collect();
                    let words = "It has no such option. The ones it has are listed below.";
                    Err(Receipt::Failed(Reason::new(words).seeing(names)))
                }
            }
        });
        // Once it is picked it is done, whatever becomes of the list. The end of the call closes that again.
        let _ = self.fold();
        picked
    }

    /// Shows its options, or closes it again if none came: they may come later, or be there and not be read any more.
    pub(crate) fn unfold(&mut self, of: &Control) -> Result<(), Receipt> {
        let mut opened = false;
        let shown = self.show(of, &mut opened);
        if shown.is_err() && opened {
            self.unfolded = Some(of.clone());
            let _ = self.list(Action::Fold(of.clone()));
        }
        shown
    }

    /// A press on a control in the background sometimes gets lost, so it is asked twice.
    fn show(&mut self, of: &Control, opened: &mut bool) -> Result<(), Receipt> {
        for _ in 0..2 {
            let end = self.list(Action::Unfold(of.clone()))?.done + self.watch.limits.unfold;
            *opened = true;
            loop {
                self.look(Scope::Visible)?;
                if self.told.options(of.id).next().is_some() {
                    return Ok(());
                }
                if self.watch.now() >= end {
                    break;
                }
                self.watch.pause(end)?;
            }
        }
        Err(failed("It showed no options."))
    }

    /// Opens or closes a list, which isn't what an agent's "risky" is about.
    fn list(&mut self, action: Action) -> Result<Acted, Receipt> {
        let marked = std::mem::take(&mut self.marked);
        if let Action::Fold(of) = &action {
            self.watch.unfolding.closes(of.id);
        }
        let acted = self.carry_out(&|_| Ok(action.clone()));
        self.marked = marked;
        acted
    }

    /// Closes options we left showing, unless this step is about them.
    fn fold_unless(&mut self, step: &Step) -> Result<(), Receipt> {
        let Some(of) = &self.unfolded else { return Ok(()) };
        let uses = match &step.verb {
            Verb::Click | Verb::Choose(_) => {
                let refs = self.refs.borrow();
                let found = refs.find(&step.target, &self.told);
                // It can be one of the options that are still to come.
                let late = self.unshown == Some(of.id) && matches!(step.verb, Verb::Click) && found.is_err();
                late || found.is_ok_and(|c| c.of == Some(of.id) || c.id == of.id)
            }
            Verb::Wait(_) => true,
            _ => false,
        };
        if uses { Ok(()) } else { self.let_go() }
    }

    /// Closes options an agent asked to see, which then have to be in the answer.
    pub(crate) fn let_go(&mut self) -> Result<(), Receipt> {
        if let Some(of) = &self.unfolded {
            let at = self.at;
            self.noted.extend(self.told.options(of.id).map(|o| (at, o.line())));
        }
        self.fold()
    }

    /// No list of options is left open. One that can't be closed is told at the end.
    pub(crate) fn fold(&mut self) -> Result<(), Receipt> {
        let mut shut = Ok(());
        if let Some(of) = self.unfolded.clone() {
            shut = self.shut(&of);
            self.opened.entry(of.id).or_insert((self.at, of.clone()));
            self.unfolded = shut.is_err().then_some(of);
        }
        std::mem::take(&mut self.grabbed).then(|| self.watch.linger());
        shut
    }

    fn shut(&mut self, of: &Control) -> Result<(), Receipt> {
        self.look(Scope::Visible)?;
        let end = self.watch.now() + self.watch.limits.prove;
        let mut unsure = self.unshown == Some(of.id) || self.watch.unfolding.unsure(of.id);
        while (unsure || self.seen.options(of.id).next().is_some()) && self.watch.now() < end {
            self.list(Action::Fold(of.clone()))?;
            (self.unshown, unsure) = (None, false);
            self.watch.pause(end)?;
            self.look(Scope::Visible)?;
        }
        Ok(())
    }

    /// Reads the window for the answer once it is quiet. No list of ours is left open, also if it came up only now, or else
    /// the receipt says so. One can come again as it is closed, so after that it has to be quiet once more.
    pub(crate) fn finish(&mut self, was: &View) -> Result<(), Receipt> {
        for closed in [false, true] {
            let quiet = self.settle(was).and_then(|()| self.look(Scope::Whole));
            let ours = |of: &Control| self.unfolded.as_ref().is_some_and(|c| c.id == of.id);
            let late = |of: &Control| self.unshown == Some(of.id) || self.watch.unfolding.unsure(of.id);
            let unsure = |of: &Control| late(of) || quiet.is_err() && ours(of);
            // With its control a list is gone.
            let there =
                |of: &Control| quiet.is_err() || self.seen.partial() || self.seen.get(of.id).is_some();
            let open = |of: &Control| self.seen.options(of.id).next().is_some() || unsure(of) && there(of);
            let open: Vec<_> = self.opened.values().filter(|(_, of)| open(of)).cloned().collect();
            if closed || quiet.is_err() || open.is_empty() {
                let may = |of: &Control| usize::from(quiet.is_err() || late(of));
                let steps: BTreeSet<_> = open.iter().map(|(at, of)| (*at, LISTS[may(of)])).collect();
                self.more.extend(steps);
                return quiet;
            }
            // Each of them, also if another can't be closed.
            for (_, of) in open {
                self.unfolded = Some(of);
                let _ = self.fold();
            }
        }
        Ok(())
    }

    fn menu_item(&mut self, path: &[String]) -> Result<MenuItem, Receipt> {
        let mut at: Vec<String> = Vec::new();
        self.table.beside_paste = false;
        let told = names_pages(&self.watch.app, self.table);
        // What is refused by what was asked for is refused whether it is there or not.
        let asked = Action::Menu(MenuItem { path: path.to_vec(), leads: false });
        if !told && let Verdict::Never(no) = self.judge(asked, None) {
            return Err(self.refused(no));
        }
        // A browser's menus have the names of other pages in them, so neither they nor what is wrong are told.
        let wrong = |words: String, names| {
            if told {
                Receipt::Failed(Reason::new(words).seeing(names))
            } else {
                failed("The menus have no such item.")
            }
        };
        for (i, part) in path.iter().enumerate() {
            let items = self.watch.menu(Menu::Under(&at))?;
            let last = |item: &MenuItem| item.path.last().cloned().unwrap_or_default();
            let Some(item) = items.iter().find(|item| plain(&last(item)) == plain(part)) else {
                let names = items.iter().map(last).filter(|n| !n.is_empty());
                let names = names.map(|n| format!("menuitem \"{n}\"")).collect();
                let words =
                    format!("There is no item {} of that path. What is there is listed below.", i + 1);
                return Err(wrong(words, names));
            };
            match (i + 1 == path.len(), item.leads) {
                (true, false) => {
                    let item = item.clone();
                    self.table.beside_paste = self.beside_paste(&item)?;
                    return Ok(item);
                }
                (true, true) => return Err(wrong("That is a menu, not an item in one.".into(), Vec::new())),
                (false, false) => {
                    return Err(wrong("Part of that path is an item, not a menu.".into(), Vec::new()));
                }
                (false, true) => at.clone_from(&item.path),
            }
        }
        Err(failed("That is no menu path."))
    }

    /// Keys that stand for a menu item are that item: judged like it, and it works from behind.
    fn keys(&mut self, chord: &Chord) -> Result<Action, Receipt> {
        self.table.chord = Some(chord.clone());
        if chord.commands() {
            let items = self.watch.menu(Menu::Keys(chord))?;
            if let Some(item) = items.into_iter().find(|i| !i.leads) {
                return Ok(Action::Menu(item));
            }
        }
        self.look(Scope::Visible)?;
        Ok(Action::Keys(chord.clone(), None))
    }

    fn wait(&mut self, text: &str, limit: Duration) -> Result<Receipt, Receipt> {
        self.stays_in_front = false;
        let began = self.watch.now();
        let end = began + limit;
        let (appear, open) = (self.watch.limits.appear, self.watch.limits.open);
        let mut soon = began + appear;
        // The window before the last action, or as it was when nothing was done yet.
        let before = self.before_last.clone().unwrap_or_else(|| self.told.clone());
        let already = before.shows(text);
        let mut since = began;
        loop {
            let last = self.told.clone();
            self.look(Scope::Visible)?;
            if let Some(evidence) = Evidence::text(&self.told, began, text, already) {
                return Ok(Receipt::Confirmed(evidence));
            }
            if self.told.loading {
                soon = (self.watch.now() + appear).min(began + open);
            }
            if self.enter(soon.min(end))? {
                continue;
            }
            let now = self.watch.now();
            if !self.told.same(&last) {
                since = now;
            }
            // The app has answered with something else and gone quiet: waiting on won't help.
            let new = || self.told.texts().filter(|t| !before.texts().any(|b| b == *t));
            let answered = new().next().is_some() && !new().any(|t| t.ends_with('…'));
            if answered && !self.told.loading && now.since(since) > (limit / 4).max(Duration::from_secs(1)) {
                return Err(failed("The app answered with something else, and then nothing more happened."));
            }
            if now >= end {
                return Err(failed("It never appeared.").because(self.seen.undrawn()));
            }
            self.watch.pause(end)?;
        }
    }
}

const DISABLED: &str = "It is disabled.";
