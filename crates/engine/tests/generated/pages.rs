//! Whether a step looks for its control as long as the page may still bring it, and no longer, and takes no other for it.

use std::time::Duration;

use engine::receipt::Receipt;
use engine::{Limits, Outcome};
use hands::fake::{Snapshot, World};
use hands::{Action, Control, Moment};
use serde_json::Value;

use crate::scenario::Scenario;
use crate::truth::{Checked, before};

/// How exact the times are: a window is read again every so often, and read before it is thought about.
const ABOUT: Duration = Duration::from_millis(100);

/// The name by which a step means a control, if it does.
fn named(step: &Value) -> Option<&str> {
    let target = step["target"].as_str()?;
    let is_ref = target.strip_prefix('e').is_some_and(|n| n.parse::<u32>().is_ok());
    (["click", "open", "type", "choose"].contains(&step["do"].as_str()?) && !is_ref).then_some(target)
}

fn plain(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn of_that_name<'s>(name: &str, window: &'s Snapshot) -> Vec<&'s Control> {
    window.controls.iter().filter(|c| c.role.acts() && plain(&c.label) == plain(name)).collect()
}

pub(crate) fn pages(scenario: &Scenario, world: &World, asked: &[Moment], out: &Outcome) -> Checked {
    let limits = Limits::default();
    let ends = out.began.iter().skip(1).copied().chain([Moment(Duration::MAX)]);
    for (i, (receipt, (began, end))) in out.receipts.iter().zip(out.began.iter().zip(ends)).enumerate() {
        let Some(name) = named(&scenario.steps[i]) else { continue };
        let wrong = |what: String| Err(format!("step {} {what}", i + 1));
        let within = |at: Moment| *began <= at && at < end;
        let done: Vec<_> = world.journal.iter().filter(|e| within(e.asked)).collect();
        // An option is chosen from the list that was opened, whatever has come since. That list is also closed again.
        for e in done.iter().filter(|e| !matches!(e.action, Action::Fold(_))).take(1) {
            let alike = before(world, e.asked).map(|s| of_that_name(name, s)).unwrap_or_default();
            let its = e.action.control().is_some_and(|c| alike.iter().any(|a| a.id == c.id));
            // `choose` finds its control once, and then opens that one.
            let once = scenario.steps[i]["do"] == "choose"
                && world
                    .history
                    .iter()
                    .any(|s| within(s.at) && s.at <= e.asked && of_that_name(name, s).len() == 1);
            if its && alike.len() > 1 && !once {
                return wrong(format!("took one of {} that have that name", alike.len()));
            }
        }
        let Receipt::Failed(why) = receipt else { continue };
        // After its last step a call reads on until the window is quiet, so when a step gave up is known only about.
        let read: Vec<&Snapshot> = world.history.iter().filter(|s| within(s.at)).collect();
        let there = |s: &Snapshot| of_that_name(name, s).len();
        let about = ABOUT + limits.busy;
        let Some(last) = read.last().map(|s| s.at) else { continue };
        if why.words.contains("controls have that label") {
            if why.seen.len() < 2 || !read.iter().any(|s| there(s) > 1) {
                return wrong("says that several have its name, and doesn't list them".into());
            }
            // Which one is meant doesn't show by waiting. A list that is closed and comes up again begins anew. And an app
            // that gives no answer is waited for, whatever is known.
            for both in read.split(|s| there(s) < 2).filter(|all| !all.is_empty()) {
                let (from, to) = (both[0].at, both[both.len() - 1].at);
                let silent = world.waits.iter().filter(|w| w.0 >= from && w.1 <= to);
                let waited = to.since(from).saturating_sub(silent.map(|w| w.1.since(w.0)).sum());
                if waited > about {
                    return wrong(format!("waited {} ms though two had its name", waited.as_millis()));
                }
            }
        }
        if !why.words.starts_with("No control has that label") {
            continue;
        }
        let may_give_up = |s: &&Snapshot| {
            let loaded = read.iter().rfind(|l| l.loading && l.at <= s.at).map_or(*began, |l| l.at);
            let looked = s.at.since(*began) + ABOUT >= limits.open;
            there(s) != 1 && (looked || s.at.since(loaded) + ABOUT >= limits.appear)
        };
        if !read.iter().any(may_give_up) {
            return wrong("gave up on a control that was there, or that its page could still bring".into());
        }
        let nobody = !asked.iter().any(|at| within(*at)) && done.is_empty();
        // One that was there and isn't what it was any more is looked for afresh.
        let since = read.iter().rfind(|s| there(s) == 1).map_or(*began, |s| s.at);
        if nobody && last.since(since) > limits.open + about {
            return wrong(format!("looked for {} ms", last.since(since).as_millis()));
        }
    }
    Ok(())
}
