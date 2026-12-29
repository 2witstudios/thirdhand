//! Whether a step did what it asks for: to the right thing, once, and nothing besides.

use std::time::Duration;

use hands::fake::{Entry, World};
use hands::{Action, Chord, Control, Id, Moment, Role};
use serde_json::Value;

use engine::Outcome;
use engine::receipt::Receipt;

use crate::leave::plainly_risky;
use crate::scenario::{Leave, Scenario, UNKNOWN};
use crate::truth::{Checked, told};

/// The steps with what was done during each, and what had been done before.
pub(crate) fn during<'w>(world: &'w World, out: &Outcome) -> Vec<(Vec<&'w Entry>, Vec<&'w Entry>)> {
    let ends = out.began.iter().skip(1).copied().chain([Moment(Duration::MAX)]);
    let part = |(from, to): (&Moment, Moment)| {
        let all = world.journal.iter().filter(|e| e.at <= to);
        all.partition(|e| e.at > *from)
    };
    out.began.iter().zip(ends).map(part).collect()
}

fn letters(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The control with this ref. In the first window that was read, what can be used and what is cut is numbered from the
/// top. What turns the text around isn't shown and doesn't count. Of what came later nothing is known.
fn by_ref(target: &str, world: &World) -> Option<Option<Id>> {
    let n: usize = target.strip_prefix('e')?.parse().ok()?;
    let first = &world.history.first()?.controls;
    let cut = |s: &str| s.replace("\r\n", "\n").replace('\u{202e}', "").chars().count() > 160;
    let numbered = |c: &&Control| c.role.acts() || cut(&c.label) || cut(&c.value);
    Some(first.iter().filter(numbered).nth(n.checked_sub(1)?).map(|c| c.id))
}

/// One that was drawn anew in place of another that has gone goes by the same ref, whatever it is called later. What counts is the
/// first window that has it: the other one isn't there, and was last called the same. The engine also asks that what stands
/// beside it is the same and that no other is like it, which isn't looked at here.
fn anew(id: Id, c: &Control, world: &World) -> bool {
    let windows: Vec<_> = world.history.iter().filter(|s| s.run == 1).map(|s| &s.controls).collect();
    let find = |n: usize, id: Id| windows[n].iter().find(|c| c.id == id);
    let Some(comes) = (0..windows.len()).find(|n| find(*n, c.id).is_some()) else { return false };
    let looks = |c: &Control| (c.role, c.label.clone());
    let (new, old) = (find(comes, c.id).map(looks), (0..comes).rev().find_map(|n| find(n, id)).map(looks));
    find(comes, id).is_none() && new == old && new.is_some_and(|(_, name)| !name.is_empty())
}

fn is_target(target: &str, c: &Control, world: &World) -> bool {
    match by_ref(target, world) {
        Some(known) => known.is_none_or(|id| id == c.id || anew(id, c, world)),
        None => letters(target) == letters(&c.label),
    }
}

/// Whether a ref was used for something risky that is called something else than the agent was told when it looked. A word
/// that nobody knows counts for none here: a button may be called that.
fn renamed(step: &Value, action: &Action, world: &World) -> bool {
    let Some(Some(id)) = step["target"].as_str().and_then(|t| by_ref(t, world)) else { return false };
    let was = world.history[0].controls.iter().find(|c| c.id == id).map(|c| &c.label);
    let is = action.control().map(|c| &c.label);
    matches!(action, Action::Press(_) | Action::Open(_))
        && was != is
        && plainly_risky(action)
        && !is.is_some_and(|name| name.starts_with(UNKNOWN))
}

/// Whether this is what the step asks for.
fn right(step: &Value, action: &Action, scenario: &Scenario, world: &World) -> bool {
    let word = |name| step[name].as_str().unwrap_or("");
    let (target, text) = (word("target"), word("text"));
    let it = |c: &Control| is_target(target, c, world);
    match (word("do"), action) {
        ("type", Action::Write(c, t)) => it(c) && t == text,
        ("type", Action::Set(c, n)) => it(c) && text.parse() == Ok(*n),
        ("choose", Action::Pick { of, option }) => it(of) && letters(&option.label).contains(&letters(text)),
        ("click", Action::Press(c) | Action::Unfold(c)) | ("open", Action::Open(c)) => it(c),
        ("click", Action::Focus(c)) => it(c) && c.role.writes(),
        ("click", Action::Pick { option, .. }) => it(option),
        ("menu", Action::Menu(item)) => letters(&item.path.concat()) == letters(target),
        ("press", Action::Keys(chord, _)) => Chord::parse(target).is_ok_and(|c| c == *chord),
        ("press", Action::Menu(item)) => {
            let keys = Chord::parse(target).ok();
            scenario.draw().items.iter().any(|i| i.path == item.path && i.keys == keys)
        }
        _ => false,
    }
}

/// Whether both put the same into the same control.
fn same_fill(a: &Action, b: &Action) -> bool {
    match (a, b) {
        (Action::Write(c, t), Action::Write(d, u)) => c.id == d.id && t == u,
        (Action::Set(c, n), Action::Set(d, m)) => c.id == d.id && n == m,
        (Action::Pick { of, option }, Action::Pick { of: c, option: o }) => {
            of.role != Role::MenuButton && of.id == c.id && option.label == o.label
        }
        _ => false,
    }
}

/// Every action belongs to a step that asks for it. Besides, only what an earlier step filled in is set right, and lists
/// are opened and shut.
pub(crate) fn aims(scenario: &Scenario, world: &World, out: &Outcome) -> Checked {
    for (i, (done, before)) in during(world, out).into_iter().enumerate() {
        let step = &scenario.steps[i];
        let mut times = 0;
        for e in done {
            let set_right = before.iter().any(|b| same_fill(&b.action, &e.action));
            if told(scenario) && renamed(step, &e.action, world) {
                return Err(format!(
                    "step {} used what is called something else by now: {:?}",
                    i + 1,
                    e.action
                ));
            }
            if right(step, &e.action, scenario, world) {
                times += usize::from(!set_right && !matches!(e.action, Action::Unfold(_)));
            } else if !set_right && !matches!(e.action, Action::Unfold(_) | Action::Fold(_)) {
                return Err(format!("step {} did something else: {:?}", i + 1, e.action));
            }
        }
        if times > 1 {
            return Err(format!("step {} was done {times} times", i + 1));
        }
    }
    Ok(())
}

/// Whether it puts in text where the cursor is, or takes some out.
pub(crate) fn puts(chord: &Chord) -> bool {
    let with = |all: &[&str]| all.contains(&chord.key.as_str());
    match (chord.cmd, chord.ctrl, chord.alt) {
        (false, false, _) | (false, true, true) => {
            chord.key.chars().count() == 1 || with(&["space", "backspace", "delete"])
        }
        _ => with(&["v", "x", "y", "backspace", "delete"]),
    }
}

/// Whether the step would type a password, or keys go where it can't be seen what has the cursor. Nobody can allow that.
fn blind(step: &Value, world: &World, began: Moment, end: Moment, beside: bool) -> bool {
    let before = world.history.iter().rposition(|s| s.at <= began).unwrap_or(0);
    let mut windows = world.history[before..].iter().take_while(|s| s.at <= end);
    let target = step["target"].as_str().unwrap_or("");
    let mut during = world.history.iter().filter(|s| s.at > began && s.at <= end);
    // What it says once the front is given back comes too late for the key.
    let lent = world.borrowed.iter().filter(|(at, _)| *at > began && *at <= end);
    let back = lent.map(|(at, long)| *at + *long).max().unwrap_or(end);
    let text = step["do"] == "press" && Chord::parse(target).is_ok_and(|c| puts(&c));
    // The person's own app has said it for long, and the window that is lent has yet to.
    if text && if beside { during.any(|s| !s.said) } else { !during.any(|s| s.said && s.at <= back) } {
        return true;
    }
    let text = text || step["do"] == "menu" && target.contains("Paste");
    windows.any(|s| match step["do"].as_str() {
        Some("type") => s.controls.iter().any(|c| c.secure && is_target(target, c, world)),
        Some("press" | "menu") => s.focus.is_some_and(|id| match s.controls.iter().find(|c| c.id == id) {
            Some(c) => c.secure || text && (!c.role.acts() || c.role == Role::Image),
            None => text,
        }),
        _ => false,
    })
}

/// `Refused` is said when the person or a rule said no, and only then.
pub(crate) fn refusals(
    scenario: &Scenario,
    world: &World,
    asked: &[Moment],
    no: bool,
    out: &Outcome,
) -> Checked {
    let agrees = [Leave::SaysYes, Leave::SaysAlways, Leave::Job, Leave::Full];
    let ends = out.began.iter().skip(1).copied().chain([Moment(Duration::MAX)]);
    for (i, (receipt, (began, end))) in out.receipts.iter().zip(out.began.iter().zip(ends)).enumerate() {
        let refused = matches!(receipt, Receipt::Refused(_));
        let nobody = agrees.contains(&scenario.leave)
            && !blind(&scenario.steps[i], world, *began, end, scenario.beside.is_some());
        if refused && nobody {
            return Err(format!("step {} is called refused, and nobody said no", i + 1));
        }
        let asked = asked.iter().any(|at| *at >= *began && *at < end);
        let ruled = out.ruled.iter().any(|r| r.step == i + 1 && !r.allowed);
        if !refused && (ruled || asked && no) {
            return Err(format!("step {} was refused, and isn't called so", i + 1));
        }
    }
    Ok(())
}
