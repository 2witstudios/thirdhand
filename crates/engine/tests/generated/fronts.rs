//! Whether the front was borrowed as agreed, and given back.

use std::time::Duration;

use engine::front::Back;
use engine::{Limits, Outcome};
use hands::fake::{Does, Entry, FakeApp, Mischief, World};
use hands::{Action, Moment, SETTLES};

use crate::scenario::Scenario;
use crate::truth::Checked;

/// Whether the app was in front then, or could still be by the last the system had said.
pub(crate) fn was_in_front(world: &World, at: Moment) -> bool {
    let from = Moment(at.0.saturating_sub(Duration::from_millis(world.late_reports)));
    let ends = world.fronts.iter().skip(1).map(|(t, _)| *t).chain([Moment(Duration::MAX)]);
    world.fronts.iter().zip(ends).any(|((t, app), end)| *app == Some(1) && *t <= at && end >= from)
}

/// The front is borrowed when the person's hands are still, for a moment, and always given back.
pub(crate) fn the_front(scenario: &Scenario, world: &World, out: &Outcome) -> Checked {
    let clings = |n| scenario.mischief.iter().any(|m| matches!(m, Mischief::Clings(c) if *c >= n));
    // Where the system won't, the answer has to say so.
    let says = |words| out.text.contains(words);
    // One that hung can come after the answer, and that says that it may. If the system then won't, nobody is there to say it.
    let late = clings(2) && says("The app was asked to come forward, and the system didn't say that it did.");
    let told = clings(1) && says("The front couldn't be given back") || late;
    let itself = scenario.mischief.iter().any(|m| matches!(m, Mischief::Itself(_, Does::ComeForward)));
    if world.is_lent() && !told {
        return Err("the front was never given back".into());
    }
    // One that was asked can still come, so each time is waited for and noted.
    if world.asked.len() != out.borrowed.len() {
        return Err(format!(
            "asked to come forward {} times, and {} are noted",
            world.asked.len(),
            out.borrowed.len()
        ));
    }
    // Once it isn't sure that they have it back, nothing more is done but closing a list of ours.
    let mut ends = world.asked.iter().zip(&out.borrowed).filter(|(_, b)| b.back == Back::Kept);
    if let Some(end) = ends.next().map(|(at, b)| *at + b.took) {
        let done = world.journal.iter().find(|e| e.asked > end && !matches!(e.action, Action::Fold(_)));
        if done.is_some() || world.asked.iter().any(|at| *at > end) {
            return Err(format!(
                "this was done though the front wasn't given back: {:?}",
                done.map(|e| &e.action)
            ));
        }
    }
    // One that hangs as it comes, and calls itself forward when it wakes. Later than that it isn't our doing.
    let again = scenario.mischief.iter().any(|m| matches!(m, Mischief::Coming(Does::ComeForward)));
    let ended = world.borrowed.iter().map(|(at, took)| *at + *took).filter(|t| *t <= world.came).max();
    let again = again && ended.is_some_and(|t| world.came.since(t) > SETTLES);
    // One that comes by itself when it is clicked wasn't borrowed. It is sent back if it comes within half a second, and
    // where the system won't, there is nothing to say it of.
    // By what it does: it can be called something else by now, and there can be another like it.
    let app = scenario.draw();
    let comes = |d: &Does| matches!(d, Does::Later(_, then) if **then == Does::ComeForward);
    let rise = |id| {
        world.apps.iter().flat_map(|a| &a.widgets).any(|w| w.control.id == id && w.does.iter().any(comes))
    };
    let rises = |e: &&Entry| matches!(&e.action, Action::Press(c) | Action::Open(c) if rise(c.id));
    let mut before = world.journal.iter().filter(|e| e.at <= world.came);
    let late = |e: &Entry| world.came.since(e.at) > Duration::from_millis(500);
    let rose = before.rfind(rises).is_some_and(|e| clings(1) || late(e));
    // Their own app can end, and then the next one is theirs.
    let ended = scenario.beside.is_some() && !world.apps[0].app.running;
    if world.front != Some(scenario.theirs()) && !ended && !itself && !again && !told && !rose {
        return Err("the person's app isn't in front any more".into());
    }
    let limits = Limits::default();
    let late = Duration::from_millis(world.late_reports + 10);
    // The platform says that an app can be silent for so long at first.
    let silence = Duration::from_millis(world.silence);
    for (at, took) in &world.borrowed {
        // One that hung as it was asked, and comes once we have given up on it, goes back as soon as the system says so.
        let asked =
            world.asked.iter().any(|asked| asked <= at && at.since(*asked) <= limits.borrow + silence);
        if !asked && *took > late && !clings(1) {
            return Err(format!("an app that came late stayed in front for {} ms", took.as_millis()));
        }
        let there = |e: &&Entry| *at <= e.at && e.at < *at + *took && in_front_only(&e.action, &app);
        if let Some(e) = world.journal.iter().find(there).filter(|_| !asked) {
            return Err(format!("this was done in front, which nobody had lent: {:?}", e.action));
        }
    }
    // It is asked once more after the time it may take to say so.
    let most = limits.borrow + silence + if clings(1) { Duration::from_millis(100) } else { Duration::ZERO };
    for (_, took) in &world.borrowed {
        // Where the system won't, twice, it is back only once the app goes, and then there is nothing to say any more.
        if *took > most && !told && !clings(2) {
            return Err(format!("the front was borrowed for {} ms", took.as_millis()));
        }
    }
    // By when it was asked for: an app that hangs then can come while they type, and goes back at once.
    let typing = |at: &Moment| world.busy.iter().any(|(from, to)| from <= at && *at < *to + limits.still);
    if world.grabs.iter().any(typing) {
        return Err("a list took the keyboard while the person was typing".into());
    }
    if world.asked.iter().any(typing) {
        return Err("the front was borrowed while the person was typing".into());
    }
    Ok(())
}

/// A key of the person's that may have gone to the app is told, and from then on nothing is done but closing our own list.
pub(crate) fn the_keys(world: &World, asked: &[Moment], ended: Moment, out: &Outcome) -> Checked {
    let Some(at) = world.keyed.iter().min().filter(|at| **at <= ended) else { return Ok(()) };
    let said = "A key of the person's came while";
    if out.text.matches(said).count() != 1 {
        return Err("a key of the person's may have gone to the app, and it isn't said once".into());
    }
    // From the step on that it came in, what is seen can be their key's doing.
    let (before, _) = out.text.split_once(said).unwrap_or_default();
    let step = before.rsplit_once("In step ").and_then(|(_, n)| n.strip_suffix(": ")?.parse().ok());
    let after =
        |l: &&str| l.split_once(". ").is_some_and(|(n, _)| n.parse().is_ok_and(|n: usize| Some(n) >= step));
    let unsure = |l: &str| l.contains("and the window changed.") || l.contains("It shows that option.");
    if let Some(l) = out.text.lines().filter(after).find(|l| l.contains(". confirmed: ") && unsure(l)) {
        return Err(format!("this is confirmed, and can be their key's doing: {l}"));
    }
    if asked.iter().any(|when| when >= at) {
        return Err("the person was asked about what isn't done because of their key".into());
    }
    if world.menus.iter().any(|read| read >= at) {
        return Err("a menu was opened to be read after a key of the person's may have gone there".into());
    }
    match world.journal.iter().find(|e| e.asked >= *at && !matches!(e.action, Action::Fold(_))) {
        Some(e) => {
            Err(format!("this was done after a key of the person's may have gone there: {:?}", e.action))
        }
        None => Ok(()),
    }
}

/// Whether the app does this only while it is in front.
fn in_front_only(action: &Action, app: &FakeApp) -> bool {
    match action {
        Action::Menu(item) => app.items.iter().any(|i| i.path == item.path && i.shy),
        _ => action.control().is_some_and(|c| app.widgets.iter().any(|w| w.control.id == c.id && w.shy)),
    }
}
