//! A whole plan on one card. What it may hold is PurePoint's contract: a card that breaks it isn't shown.

use serde_json::Value;

use crate::question::{LONGEST_QUESTION, UNANSWERED};

/// Lines on one card.
const LINES: usize = 100;
/// Characters in all of them.
const ALL: usize = 8_000;

/// Whether one card holds these lines. Each says something, and none is longer than a question.
pub fn plan_fits(lines: &[String]) -> bool {
    let long = |line: &String| line.chars().count();
    (1..=LINES).contains(&lines.len())
        && lines.iter().all(|l| !l.trim().is_empty() && long(l) <= LONGEST_QUESTION)
        && lines.iter().map(long).sum::<usize>() <= ALL
}

/// Whether nobody was asked because the machine can't show a plan, or not this one. Whoever says so falsely gains
/// nothing: the person is asked all the same.
pub(crate) fn unshown(answer: &Value) -> bool {
    let why = &answer["_meta"][UNANSWERED];
    answer["action"] == "cancel" && ["plan", "invalid"].iter().any(|w| why == w)
}
