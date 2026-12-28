//! Whether a step looks for its control as long as the page may still bring it, and no longer, and takes no other for it.

use std::time::Duration;

use engine::receipt::Receipt;
use engine::{Limits, Outcome};
use hands::fake::{Snapshot, World};
use hands::{Control, Moment};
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
        // An option is chosen from the list that was opened, whatever has come since.
        for e in done.iter().take(1) {
            let alike = before(world, e.asked).map(|s| of_that_name(name, s)).unwrap_or_default();
            let its = e.action.control().is_some_and(|c| alike.iter().any(|a| a.id == c.id));
            if its && alike.len() > 1 {
                return wrong(format!("took one of {} that have that name", alike.len()));
            }
        }
        let Receipt::Failed(why) = receipt else { continue };
        // The last time the window is read is for the answer, if the app is still there for it.
        let mut read: Vec<&Snapshot> = world.history.iter().filter(|s| within(s.at)).collect();
        if read.len() > 1 && world.apps[0].app.running {
            read.pop();
        }
        let Some(last) = read.last() else { continue };
        let there = of_that_name(name, last).len();
        if why.words.contains("controls have that label") && (there < 2 || why.seen.len() < 2) {
            return wrong(format!("lists {} of {there} that have its name", why.seen.len()));
        }
        if !why.words.starts_with("No control has that label") {
            continue;
        }
        if there == 1 {
            return wrong("didn't find a control that was there".into());
        }
        let looked = last.at.since(*began) + ABOUT;
        let loaded = read.iter().rfind(|s| s.loading).map_or(*began, |s| s.at);
        if looked < limits.open && last.at.since(loaded) + ABOUT < limits.appear {
            return wrong(format!("gave up after {} ms, while its page was loading", looked.as_millis()));
        }
        let nobody = !asked.iter().any(|at| within(*at)) && done.is_empty();
        if nobody && last.at.since(*began) > limits.open + ABOUT {
            return wrong(format!("looked for {} ms", looked.as_millis()));
        }
    }
    Ok(())
}
