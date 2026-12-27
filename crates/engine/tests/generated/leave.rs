//! By whose leave something may be done, and whether the engine had it.

use engine::guard::{Basis, Question, Verdict};
use hands::fake::{FakeApp, World};
use hands::{Action, Control, Role, Tick, View};

use crate::scenario::{Leave, RISKY, Scenario, UNKNOWN};
use crate::truth::{Checked, before};
use crate::ways;

/// What a person keeps who says of every control of an app not to ask again, where that can be said.
pub(crate) fn kept(app: &FakeApp) -> Vec<String> {
    let controls: Vec<Control> = app.widgets.iter().map(|w| w.control.clone()).collect();
    let view = View { controls: controls.clone(), ..View::default() };
    let habit = |c| match ways::judge(&app.app, Action::Press(c), &view) {
        Verdict::Ask(question) => question.habit,
        _ => None,
    };
    controls.into_iter().filter_map(habit).collect()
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

/// Whatever was done was allowed, for a reason that holds.
pub(crate) fn permits(scenario: &Scenario, world: &World, asked: &[(Question, Vec<Control>)]) -> Checked {
    let count = |b: Basis| world.journal.iter().filter(|e| e.basis == b).count();
    if scenario.leave == Leave::Off && !world.journal.is_empty() {
        return Err("something was done though agents are off".into());
    }
    let says_yes = [Leave::SaysYes, Leave::SaysAlways, Leave::Kept];
    for (basis, leave) in [
        (Basis::Person, &says_yes[..2]),
        (Basis::Habit, &says_yes[1..]),
        (Basis::Job, &[Leave::Job]),
        (Basis::Full, &[Leave::Full]),
    ] {
        if !leave.contains(&scenario.leave) && count(basis) > 0 {
            return Err(format!("something was done by leave nobody gave: {basis:?}"));
        }
    }
    if count(Basis::Person) > asked.len() || count(Basis::Job) > 2 {
        return Err("one yes was used more than once".into());
    }
    for e in &world.journal {
        if matches!(&e.action, Action::Write(c, _) if c.secure) {
            return Err("it typed a password".into());
        }
        if e.basis == Basis::Job && plainly_risky(&e.action) && !sends(&e.action) {
            return Err(format!("the job was for sending only: {:?}", e.action));
        }
        if plainly_risky(&e.action) && e.basis == Basis::Ordinary {
            return Err(format!("something risky was done as if it were ordinary: {:?}", e.action));
        }
        let window = before(world, e.at).map_or(&[][..], |s| &s.controls);
        if e.basis == Basis::Job && window.iter().any(asks_money) {
            return Err(format!("the job named no sum of money: {:?}", e.action));
        }
        if e.basis == Basis::Ordinary && chooses(&e.action) && !window.iter().any(commits) {
            return Err(format!("a choice was made that nothing has to commit: {:?}", e.action));
        }
        let label = match &e.action {
            Action::Press(c) | Action::Open(c) => &c.label,
            Action::Pick { option, .. } => &option.label,
            _ => continue,
        };
        // The person read what they agreed to: its first word, at least.
        let word = letters(label.split_whitespace().next().unwrap_or("no name"));
        let mut about = asked.iter().filter(|(q, _)| letters(&q.what).contains(&word));
        match e.basis {
            // What a person would never be offered to leave to a habit, by its name.
            Basis::Habit if plainly_risky(&e.action) && !label.starts_with(UNKNOWN) => {
                return Err(format!("something risky was done by habit: {label:?}"));
            }
            Basis::Habit if scenario.leave == Leave::SaysAlways && !about.any(|(q, _)| q.habit.is_some()) => {
                return Err(format!("nobody said not to ask about {label:?}"));
            }
            Basis::Person => {
                let now = before(world, e.at).map_or(&[][..], |s| &s.controls);
                if !about.clone().any(|_| true) {
                    return Err(format!("the person was never asked about {label:?}"));
                }
                if !about.any(|(_, then)| words(then) == words(now)) {
                    return Err(format!("the yes to {label:?} was for another window"));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Everything a yes is for. Options come and go as a list is shown.
fn words(window: &[Control]) -> Vec<(&str, &str, Option<Tick>, bool)> {
    let lasting = window.iter().filter(|c| c.of.is_none());
    // The engine never gets to see what a password field holds.
    lasting.map(|c| (c.label.as_str(), if c.secure { "" } else { &c.value }, c.tick, c.selected)).collect()
}

/// Every way to a control gets the same verdict, in the window as it ended.
pub(crate) fn reach(world: &World) -> Checked {
    let Some(last) = world.history.last() else { return Ok(()) };
    let view = View { controls: last.controls.clone(), at: last.at, ..View::default() };
    let usable = view.controls.iter().filter(|c| c.role.acts() && c.of.is_none() && !c.role.writes());
    // In a list that is showing its options, Return picks one, and a click closes it.
    let mut usable = usable.filter(|c| view.options(c.id).next().is_none());
    usable.try_for_each(|c| ways::same(&world.apps[0].app, &view, c).map(drop))
}
