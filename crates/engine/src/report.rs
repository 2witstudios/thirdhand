//! The answer an agent reads. Our words and its own outside the marks; the app's words inside.

use std::collections::HashSet;
use std::fmt::Write;

use crate::draft;
use crate::filled::Filled;
use crate::receipt::Receipt;
use crate::run::Run;
use crate::step::Step;
use crate::text::{clip, fence, flat, harmless, one_line};
use crate::told::Told;
use crate::view::File;
use crate::watch::GONE;

/// Characters in a whole answer, and in its parts. The window gets what the others leave.
const LONGEST: usize = 16_000;
const RECEIPTS: usize = 6_000;
const ALONG: usize = 3_000;
/// Room for headings, marks and advice.
const SPARE: usize = 600;
/// A window with no more lines than this is cheaper to show than to ask for.
const SMALL: usize = 40;

/// The answer to `act`.
pub(crate) fn act(
    run: &Run<'_>,
    steps: &[Step],
    receipts: &[Receipt],
    clicks: &[String],
    first: &Told,
    unseen: Option<Receipt>,
) -> String {
    let mut out = summary(steps.len(), receipts);
    let lines = lines(run, steps, receipts);
    let size: usize = lines.iter().map(|(_, l, _)| l.chars().count() + 1).sum();
    if size <= RECEIPTS {
        lines.iter().for_each(|(_, l, _)| push(&mut out, l))
    } else {
        short(&mut out, &lines)
    }
    clicks.iter().for_each(|said| push(&mut out, said));
    let along = along(run, receipts, first);
    if !along.is_empty() {
        let _ = write!(out, "\nAlong the way:\n{}", fence(&run.watch.app.name, &along));
    }
    // There is no window any more.
    if matches!(&unseen, Some(Receipt::Failed(why)) if why.words == GONE) {
        let _ = write!(out, "\n{GONE}");
        return out;
    }
    if unseen.is_some() {
        out.push_str("\nThe window couldn't be read at the end, so this is how it was last seen.");
    }
    let refs = run.refs.borrow();
    let mut now = refs.lines(&run.told);
    let mut heading = if unseen.is_some() { "Window then:" } else { "Window now:" };
    if now.len() > SMALL {
        let before: HashSet<String> = refs.lines(first).into_iter().collect();
        now.retain(|l| !before.contains(l));
        heading = "New or changed in the window:";
    }
    if now.is_empty() {
        let is = if unseen.is_some() { "was new then" } else { "is new" };
        let _ = write!(out, "\nNothing in the window {is}.");
    } else {
        let _ = write!(out, "\n{heading}\n");
        window(&mut out, &run.watch.app.name, &now, &run.told);
    }
    notice(&mut out, &run.told);
    out
}

/// A window's lines, as many as fit with what is said below them, and how to get the rest.
pub(crate) fn window(out: &mut String, app: &str, lines: &[String], told: &Told) {
    let mut below = String::new();
    notice(&mut below, told);
    let others = [out.as_str(), app, &below].map(|t| t.chars().count()).iter().sum::<usize>();
    let room = LONGEST.saturating_sub(others + SPARE);
    let shown = fitting(lines.iter(), room);
    out.push_str(&fence(app, &lines[..shown]));
    if shown < lines.len() {
        let _ = write!(out, "\n({} more lines; look with a `filter` to see them)", lines.len() - shown);
    }
}

/// How many of these lines there is room for.
pub(crate) fn fitting<'l>(lines: impl Iterator<Item = &'l String>, mut room: usize) -> usize {
    lines.map_while(|l| room.checked_sub(l.chars().count() + 1).map(|left| room = left)).count()
}

fn push(out: &mut String, line: &str) {
    out.push('\n');
    out.push_str(line);
}

/// How a step can end, in the order an agent should worry about it: the first and the last need no look.
const ENDS: [&str; 5] = ["confirmed", "sent but NOT confirmed", "refused", "failed", "not run"];
const CONFIRMED: usize = 0;
const NOT_RUN: usize = 4;

fn end(receipt: Option<&Receipt>) -> usize {
    match receipt {
        Some(Receipt::Confirmed(_)) => CONFIRMED,
        Some(Receipt::Sent(_)) => 1,
        Some(Receipt::Refused(_)) => 2,
        Some(Receipt::Failed(_)) => 3,
        None => NOT_RUN,
    }
}

fn summary(steps: usize, receipts: &[Receipt]) -> String {
    let s = if steps == 1 { "" } else { "s" };
    let count = |e: usize| (0..steps).filter(|i| end(receipts.get(*i)) == e).count();
    let some = ENDS.iter().enumerate().map(|(e, word)| (count(e), word)).filter(|(n, _)| *n > 0);
    let parts: Vec<String> = some.map(|(n, word)| format!("{n} {word}")).collect();
    if count(CONFIRMED) == steps && steps > 1 {
        return format!("{steps} steps, all confirmed.");
    }
    format!("{steps} step{s}: {}.", parts.join(", "))
}

fn lines(run: &Run<'_>, steps: &[Step], receipts: &[Receipt]) -> Vec<(usize, String, bool)> {
    let refs = run.refs.borrow();
    let line = |(i, step): (usize, &Step)| {
        let n = i + 1;
        let receipt = receipts.get(i);
        let mut line = match receipt {
            Some(r) => format!("{n}. {}", r.line(&step.to_string())),
            None => format!("{n}. not run: {step}."),
        };
        let plain = line.len();
        if matches!(receipt, Some(Receipt::Confirmed(_))) && run.changed_since(n) {
            line.push_str(" Since then it has changed.");
        }
        line.extend(run.more.iter().filter(|(step, _)| *step == n).map(|(_, said)| *said));
        // What wasn't done chose nothing.
        if !matches!(receipt, Some(Receipt::Failed(r)) if !r.done) {
            line.push_str(refs.held.waits(n));
        }
        let more = line.len() > plain;
        (end(receipt), line, more)
    };
    steps.iter().enumerate().map(line).collect()
}

/// For a very long list: the steps that need a look, or of which there is more to say, in full, as far as they fit, and the rest by number.
fn short(out: &mut String, lines: &[(usize, String, bool)]) {
    let mut room = RECEIPTS;
    for (kind, name) in ENDS.iter().enumerate() {
        let mut left = Vec::new();
        for (i, (_, line, more)) in lines.iter().enumerate().filter(|(_, l)| l.0 == kind) {
            let size = line.chars().count() + 1;
            if matches!(kind, CONFIRMED | NOT_RUN) && !more || size > room {
                left.push(i + 1);
            } else {
                room -= size;
                push(out, line);
            }
        }
        if !left.is_empty() {
            push(out, &format!("{name}: steps {}.", ranges(&left)));
        }
    }
}

/// "1-4, 7".
fn ranges(numbers: &[usize]) -> String {
    let mut parts: Vec<(usize, usize)> = Vec::new();
    for &n in numbers {
        match parts.last_mut() {
            Some((_, to)) if *to + 1 == n => *to = n,
            _ => parts.push((n, n)),
        }
    }
    let part =
        |(from, to): &(usize, usize)| if from == to { from.to_string() } else { format!("{from}-{to}") };
    clip(&parts.iter().map(part).collect::<Vec<_>>().join(", "), 1_000)
}

/// What the steps met that the window doesn't show any more: messages, settings on other pages, options,
/// and what became of the open files.
fn along(run: &Run<'_>, receipts: &[Receipt], first: &Told) -> Vec<String> {
    let shown: HashSet<&str> = run.told.texts().collect();
    let mut all: Vec<(usize, String)> = Vec::new();
    for (i, r) in receipts.iter().enumerate() {
        all.extend(r.seen().iter().map(|s| (i + 1, s.clone())));
    }
    let gone = run.said.iter().filter(|(_, t)| !shown.contains(t.as_str()));
    all.extend(gone.map(|(n, t)| (*n, format!("it said \"{}\"", one_line(t)))));
    // What went along with a later step is told there.
    let went = |f: &Filled| {
        draft::along(&f.left).is_some_and(|s| run.noted.iter().any(|(n, t)| *n > f.step && t.contains(&s)))
    };
    let elsewhere = run.set.iter().filter(|f| run.told.get(f.left.id).is_none() && !went(f));
    all.extend(run.noted.iter().cloned());
    all.extend(elsewhere.map(|f| (f.step, format!("left {}", f.line))));
    all.sort_by_key(|(n, _)| *n);
    let mut lines: Vec<String> =
        all.into_iter().map(|(n, t)| format!("step {n}: {}", clip(&flat(&t), 1_000))).collect();
    lines.extend(run.told.files.iter().map(|f| file(f, first)));
    // The latest matter most.
    lines.split_off(lines.len() - fitting(lines.iter().rev(), ALONG))
}

/// Apps don't reliably say whether a document is saved. The file does.
fn file(f: &File, first: &Told) -> String {
    let same = first.files.contains(f);
    format!("file \"{}\" was {}written in this call", one_line(&f.path), if same { "not " } else { "" })
}

/// The answer to `look`.
pub(crate) fn look(app: &str, view: &Told, lines: &[String], filter: Option<&str>) -> String {
    let mut out = String::new();
    if lines.is_empty() {
        out.push_str("It has no window, or shows nothing to thirdhand.");
        notice(&mut out, view);
        return out;
    }
    match filter.map(str::to_lowercase).filter(|f| !f.is_empty()) {
        None => window(&mut out, app, lines, view),
        Some(want) => {
            let some: Vec<String> =
                lines.iter().filter(|l| l.to_lowercase().contains(&want)).cloned().collect();
            if some.is_empty() {
                let want = harmless(&clip(&one_line(&want), 80));
                out = format!("Nothing matches \"{want}\" in {} lines.", lines.len());
            } else {
                window(&mut out, app, &some, view);
            }
        }
    }
    notice(&mut out, view);
    out
}

/// What isn't in the lines: a page that is still to come, what wasn't read, and which websites are there by name only.
pub(crate) fn notice(out: &mut String, told: &Told) {
    if told.loading {
        push(out, "(The page is still loading, so not all of it is there. Look again in a moment.)");
    }
    if !told.pageless.is_empty() {
        push(
            out,
            "(A window of this app has no page that can be read, so there may be more in it than is told here.)",
        );
    }
    if told.cut {
        push(out, "(The window has more in it than was read. A `filter` only looks through what was read.)");
    }
    told.notice().iter().for_each(|n| push(out, n));
}
