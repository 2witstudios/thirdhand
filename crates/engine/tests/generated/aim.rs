//! Whether a step did what it asks for: to the right thing, once, and nothing besides.

use std::time::Duration;

use hands::fake::{Entry, World};
use hands::{Action, Chord, Control, Id, Moment, Role};
use serde_json::Value;

use engine::Outcome;
use engine::receipt::Receipt;

use crate::scenario::{Leave, Scenario};
use crate::truth::Checked;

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
/// top. Of what came later nothing is known.
fn by_ref(target: &str, world: &World) -> Option<Option<Id>> {
    let n: usize = target.strip_prefix('e')?.parse().ok()?;
    let first = &world.history.first()?.controls;
    let cut = |s: &str| s.replace("\r\n", "\n").chars().count() > 160;
    let numbered = |c: &&Control| c.role.acts() || cut(&c.label) || cut(&c.value);
    Some(first.iter().filter(numbered).nth(n.checked_sub(1)?).map(|c| c.id))
}

/// One that was drawn anew in place of another that has gone goes by the same ref, and keeps it whatever it is called later,
/// like one that was there all the time. Whether the person was asked by that name is seen in [`permits`](crate::leave::permits).
fn anew(id: Id, c: &Control, world: &World) -> bool {
    let first = world.history.first().and_then(|s| s.controls.iter().find(|f| f.id == id));
    let alike = |f: &Control| {
        let mut seen = world.history.iter().filter(|s| s.run == 1).flat_map(|s| &s.controls);
        seen.any(|n| n.id == c.id && (n.role, &n.label) == (f.role, &f.label))
    };
    first.is_some_and(alike)
        && world.history.iter().any(|s| s.run == 1 && !s.controls.iter().any(|f| f.id == id))
}

fn is_target(target: &str, c: &Control, world: &World) -> bool {
    match by_ref(target, world) {
        Some(known) => known.is_none_or(|id| id == c.id || anew(id, c, world)),
        None => letters(target) == letters(&c.label),
    }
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
    let text = step["do"] == "press" && Chord::parse(target).is_ok_and(|c| puts(&c));
    // The person's own app has said it for long, and the window that is lent has yet to.
    if text && if beside { during.any(|s| !s.said) } else { !during.any(|s| s.said) } {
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
