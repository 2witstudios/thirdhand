//! A permit says whose it is, so that what one agent did never counts for another.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use engine::guard::{Guard, Verdict};
use engine::rules::{Caller, Level, Whose};
use hands::{Action, View};
use serde_json::{Value, json};

fn number(guard: &Guard, caller: &Caller) -> u64 {
    let app = hands::fake::apps::form(1).app;
    match guard.judge(&common::table(caller), common::case(app, Action::Front, &View::default()), None) {
        Verdict::Go(permit) => permit.agent(),
        other => panic!("{other:?}"),
    }
}

/// As a client that speaks for the person says it.
fn said(who: Value) -> Caller {
    let mut said = who;
    said["layers"] = json!([{"who": "machine", "name": "studio", "level": "full", "rules": []}]);
    Caller::read(&said).unwrap()
}

#[test]
fn an_agent_is_the_same_from_one_job_to_the_next_and_without_one() {
    let guard = Guard::default();
    let of = |machine: &str, agent: &str, job: Option<&str>| {
        let mut who = json!({"machine": machine, "agent": agent, "name": "Ada"});
        if let Some(job) = job {
            who["job"] = json!(job);
        }
        number(&guard, &said(who))
    };
    let one = of("studio", "ag-1", Some("turn-1"));
    assert_eq!((one, one), (of("studio", "ag-1", Some("turn-2")), of("studio", "ag-1", None)));
    // Others come over the same connection, and one of the same name can be on another machine.
    for (machine, agent) in [("studio", "ag-2"), ("laptop", "ag-1")] {
        assert_ne!(one, of(machine, agent, Some("turn-1")), "{machine} {agent}");
    }
    // Two names can't be put together so that they look like two others.
    assert_ne!(of("a\", \"b", "c", None), of("a", "b\", \"c", None));
}

#[test]
fn a_program_is_known_by_its_connection_and_never_by_its_name() {
    let guard = Guard::default();
    let of = |name: &str, connection: u64| {
        let agent = Some(Whose::Connection(connection));
        Caller { name: name.into(), agent, until_closed: true, ..Caller::at(Level::Full) }
    };
    let one = number(&guard, &of("Ada", 1));
    assert_eq!(one, number(&guard, &of("Another name", 1)));
    // Whichever guard judges: a platform hears of all of them.
    assert_eq!(one, number(&Guard::default(), &of("Ada", 1)));
    assert_ne!(one, number(&guard, &of("Ada", 2)));
    // Whatever an agent and its machine are called.
    let says = |machine: &str, agent: &str| said(json!({"machine": machine, "agent": agent}));
    for caller in [says("connection", "1"), says("1", "1"), says("connection 1", "connection 1")] {
        assert_ne!(one, number(&guard, &caller));
    }
}

#[test]
fn one_that_nobody_can_tell_is_another_each_time() {
    let guard = Guard::default();
    for who in [json!({"name": "Ada"}), json!({"machine": "studio"}), json!({"agent": "ag-1"})] {
        let caller = said(who);
        let all: std::collections::BTreeSet<u64> = (0..100).map(|_| number(&guard, &caller)).collect();
        assert_eq!(all.len(), 100);
    }
}
