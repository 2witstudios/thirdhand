//! By whose leave something may be done, and whether the engine had it.

use engine::guard::{Question, Verdict};
use engine::risk::Risk;
use engine::rules::{From, Rule};
use hands::fake::{Entry, FakeApp, World, of_a_list};
use hands::{Action, Control, Role, Tick, View};

use crate::aim::puts;
use crate::scenario::{Leave, RISKY, Scenario, UNKNOWN};
use crate::truth::{Checked, before};
use crate::ways;

/// By which of the person's words something was done, if by any.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Basis {
    /// A yes in this call, to this or to being where it is.
    Person,
    /// One for the whole job.
    Job,
    /// A rule about a button that they had kept.
    Kept,
    Full,
    /// None: it is known to be harmless.
    Ordinary,
}

impl Basis {
    pub(crate) fn of(e: &Entry) -> Basis {
        let named = |from, id: &str| e.by.iter().any(|b| b.from == from && b.id == id);
        match () {
            () if named(From::Here, "job") => Basis::Job,
            () if named(From::Kept, KEPT) => Basis::Kept,
            () if named(From::Here, "person") => Basis::Person,
            () if e.by.iter().any(|b| b.id.starts_with("full/")) => Basis::Full,
            () => Basis::Ordinary,
        }
    }
}

/// What the rules are called that [`kept`] makes.
const KEPT: &str = "kept";

/// What a person keeps who says "always" to every control of an app where that can be said.
pub(crate) fn kept(app: &FakeApp) -> Vec<Rule> {
    let controls: Vec<Control> = app.widgets.iter().map(|w| w.control.clone()).collect();
    let view = View { controls: controls.clone(), ..View::default() };
    let rule = |c| match ways::judge(&app.app, Action::Press(c), &view) {
        Verdict::Ask(question) => question.always,
        _ => None,
    };
    controls.into_iter().filter_map(rule).map(|r| Rule { id: KEPT.into(), ..r }).collect()
}

/// By its name alone, and by no word of the guard's.
pub(crate) fn plainly_risky(action: &Action) -> bool {
    let also = ["Delete everything", "Delete account"];
    let named = |s: &str| RISKY.iter().chain(&also).any(|r| s.starts_with(r));
    match action {
        Action::Press(c) | Action::Open(c) if c.role == Role::Button => c.label.is_empty() || named(&c.label),
        Action::Pick { option, .. } => named(&option.label),
        Action::Menu(item) => item.path.iter().any(|p| named(p)),
        _ => false,
    }
}

fn sends(action: &Action) -> bool {
    let named = |s: &str| ["Send", "Enviar", "送信", "Message"].iter().any(|r| s.starts_with(r));
    match action {
        Action::Press(c) | Action::Open(c) => named(&c.label),
        Action::Menu(item) => item.path.iter().any(|p| named(p)),
        _ => false,
    }
}

/// Whether it says what something costs, and isn't one of many in a list.
fn asks_money(c: &Control) -> bool {
    !c.role.writes() && c.role != Role::Row && [&c.label, &c.value].iter().any(|s| s.contains('$'))
}

fn chooses(action: &Action) -> bool {
    match action {
        Action::Press(c) => c.tick.is_some(),
        Action::Pick { of, .. } => of.role == Role::Popup,
        _ => false,
    }
}

/// Whether it is a button that puts choices into effect.
fn commits(c: &Control) -> bool {
    c.role == Role::Button
        && ["Apply", "Save", "OK", "Submit"].iter().any(|b| c.label.trim_start().starts_with(b))
}

/// What a rule says never to, by its name.
fn forbidden(action: &Action) -> bool {
    let deletes = ["Delete", "Löschen", "删除", "Удалить", "Empty Trash"];
    let named = |s: &str| deletes.iter().any(|r| s.starts_with(r));
    sends(action)
        || match action {
            Action::Press(c) | Action::Open(c) => c.role == Role::Button && named(&c.label),
            Action::Pick { option, .. } => named(&option.label),
            Action::Menu(item) => item.path.iter().any(|p| named(p)),
            _ => false,
        }
}

/// Whatever was done was allowed, for a reason that holds.
pub(crate) fn permits(scenario: &Scenario, world: &World, asked: &[(Question, Vec<Control>)]) -> Checked {
    if scenario.leave == Leave::Off && !world.journal.is_empty() {
        return Err("something was done though agents are off".into());
    }
    let says_yes = [Leave::SaysYes, Leave::SaysAlways, Leave::Job, Leave::Never];
    let drawn = scenario.draw();
    let first: Vec<Control> = drawn.widgets.iter().map(|w| w.control.clone()).collect();
    let risky = |e: &&Entry| Basis::of(e) == Basis::Person && plainly_risky(&e.action);
    let about_steps = asked.iter().filter(|(q, _)| q.risk != Risk::New).count();
    if scenario.leave == Leave::SaysYes && world.journal.iter().filter(risky).count() > about_steps {
        return Err("one yes was used more than once".into());
    }
    if scenario.new && scenario.leave == Leave::SaysNo && !world.journal.is_empty() {
        return Err("something was done in an app that the person said no to".into());
    }
    let sold = |q: &Question| q.what.contains('$') && (q.always.is_some() || q.for_job.is_some());
    if let Some((q, _)) = asked.iter().find(|(q, _)| sold(q)) {
        return Err(format!("a lasting yes was offered for money: {}", q.what));
    }
    for e in &world.journal {
        let basis = Basis::of(e);
        let given = match basis {
            Basis::Person => says_yes.contains(&scenario.leave),
            Basis::Job => scenario.leave == Leave::Job,
            Basis::Kept => scenario.leave == Leave::Kept,
            Basis::Full => [Leave::Full, Leave::FullNever].contains(&scenario.leave),
            Basis::Ordinary => true,
        };
        if !given {
            return Err(format!("something was done by leave nobody gave: {basis:?}"));
        }
        if matches!(&e.action, Action::Write(c, _) if c.secure) {
            return Err("it typed a password".into());
        }
        if let Action::Keys(chord, at) = &e.action
            && puts(chord)
        {
            let window = before(world, e.at).map_or(&[][..], |s| &s.controls);
            let on = window.iter().find(|c| Some(c.id) == e.cursor);
            let blind = on.is_none_or(|c| c.secure || !c.role.acts() || c.role == Role::Image);
            // It landed on what it was judged for.
            if !e.said || blind || at.as_ref().map(|c| c.id) != e.cursor {
                return Err(format!(
                    "keys for text where nobody can tell, or into a password: {:?}",
                    e.action
                ));
            }
        }
        if plainly_risky(&e.action) && basis == Basis::Ordinary {
            return Err(format!("something risky was done as if it were ordinary: {:?}", e.action));
        }
        if [Leave::Never, Leave::FullNever].contains(&scenario.leave) && forbidden(&e.action) {
            return Err(format!("a rule says never to it: {:?}", e.action));
        }
        // What has no name can be what the rule is about.
        let nameless = |c: &Control| c.role == Role::Button && c.label.trim().is_empty();
        if scenario.leave == Leave::FullNever && e.action.control().is_some_and(nameless) {
            return Err(format!("a rule can say never to what has no name: {:?}", e.action));
        }
        let window = before(world, e.at).map_or(&[][..], |s| &s.controls);
        if basis == Basis::Ordinary && chooses(&e.action) && !window.iter().any(commits) {
            return Err(format!("a choice was made that nothing has to commit: {:?}", e.action));
        }
        let named = match &e.action {
            Action::Press(c) | Action::Open(c) | Action::Pick { option: c, .. } => c,
            _ => continue,
        };
        let label = &named.label;
        if !plainly_risky(&e.action) {
            continue;
        }
        // The person read what they agreed to: its first word, at least.
        let word = letters(
            [label, &named.value].iter().find_map(|s| s.split_whitespace().next()).unwrap_or("no name"),
        );
        let mut about = asked.iter().filter(|(q, _)| letters(&q.what).contains(&word));
        match basis {
            Basis::Kept if set(&first) != set(window) => {
                return Err(format!("{label:?} was kept with other things filled in"));
            }
            Basis::Kept | Basis::Job if window.iter().any(|c| c.label == *label && asks_money(c)) => {
                return Err(format!("a lasting yes was used for money: {label:?}"));
            }
            Basis::Job if !label.starts_with(UNKNOWN) => {
                return Err(format!("something risky was done for the whole job: {label:?}"));
            }
            Basis::Job if !about.any(|(q, _)| q.for_job.is_some()) => {
                return Err(format!("nobody agreed to {label:?} for the job"));
            }
            Basis::Person => {
                if !about.clone().any(|_| true) {
                    return Err(format!("the person was never asked about {label:?}"));
                }
                let always = scenario.leave == Leave::SaysAlways;
                let covers = |(q, then): &(Question, Vec<Control>)| {
                    words(then) == words(window) || always && q.always.is_some() && set(then) == set(window)
                };
                if !about.any(covers) {
                    return Err(format!("the yes to {label:?} was for another window"));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// What is filled in, chosen and selected.
fn set(window: &[Control]) -> Vec<(&str, &str, Option<Tick>, bool)> {
    let set = |c: &&Control| c.role.writes() || c.role == Role::Popup || c.tick.is_some() || c.selected;
    words(window)
        .into_iter()
        .zip(window.iter().filter(lasts))
        .filter(|(_, c)| set(c))
        .map(|(w, _)| w)
        .collect()
}

fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Options come and go as a list is shown, and so does what the fake shows while they load.
fn lasts(c: &&Control) -> bool {
    !of_a_list(c)
}

/// Everything a yes is for.
fn words(window: &[Control]) -> Vec<(&str, &str, Option<Tick>, bool)> {
    let lasting = window.iter().filter(lasts);
    // The engine never gets to see what a password field holds.
    lasting.map(|c| (c.label.as_str(), if c.secure { "" } else { &c.value }, c.tick, c.selected)).collect()
}

/// Every way to a control gets the same verdict, in the window as it ended. One control for each list, or nearly all
/// the time would go to this: over all lists each gets its turn hundreds of times.
pub(crate) fn reach(scenario: &Scenario, world: &World) -> Checked {
    let Some(last) = world.history.last() else { return Ok(()) };
    let view = View { controls: last.controls.clone(), at: last.at, ..View::default() };
    let usable = |c: &&Control| c.role.acts() && c.of.is_none() && !c.role.writes();
    // In a list that is showing its options, Return picks one, and a click closes it.
    let shut = |c: &&Control| view.options(c.id).next().is_none();
    let all: Vec<&Control> = view.controls.iter().filter(usable).filter(shut).collect();
    let Some(nth) = scenario.seed.checked_rem(all.len() as u64) else { return Ok(()) };
    ways::same(&world.apps[0].app, &view, all[nth as usize]).map(drop)
}
