//! A permit says whose it is, so that what one agent did never counts for another.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use engine::guard::{Guard, Verdict};
use engine::rules::{Caller, Level};
use hands::{Action, View};

fn agent(guard: &Guard, name: &str, job: Option<&str>) -> u64 {
    let caller = Caller { name: name.into(), job: job.map(str::to_owned), ..Caller::at(Level::Full) };
    let app = hands::fake::apps::form(1).app;
    match guard.judge(&common::table(&caller), common::case(app, Action::Front, &View::default()), None) {
        Verdict::Go(permit) => permit.agent(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_agent_is_known_by_its_job_and_not_by_its_name() {
    let guard = Guard::default();
    let one = agent(&guard, "Ada", Some("connection 1"));
    assert_eq!(one, agent(&guard, "Another name", Some("connection 1")));
    // Whichever guard judges: a platform hears of all of them.
    assert_eq!(one, agent(&Guard::default(), "Ada", Some("connection 1")));
    assert_ne!(one, agent(&guard, "Ada", Some("connection 2")));
}

#[test]
fn one_that_nobody_can_tell_is_another_each_time() {
    let guard = Guard::default();
    let all: std::collections::BTreeSet<u64> = (0..100).map(|_| agent(&guard, "Ada", None)).collect();
    assert_eq!(all.len(), 100);
}
