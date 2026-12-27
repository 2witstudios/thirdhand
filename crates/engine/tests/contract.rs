//! `docs/contract.md` is right: each example in it is run, and has to answer letter by letter.
//!
//! `UPDATE=1 cargo test -p engine --test contract` writes the answers into the document, to be read
//! before they are committed.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::Desk;
use hands::fake::{Manner, Twist, apps};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/contract.md");
const OPEN: &str = "```example\n";

/// The answer to an example's first half.
fn answer(setup: &str) -> String {
    let mut form = apps::form(1);
    let mut steps = None;
    let mut twists = Vec::new();
    let mut yes = true;
    for line in setup.lines() {
        match line {
            "app: form" => {}
            "app: contacts" => form = apps::contacts(1),
            "the app never says it handled a press" => form.manner = Manner::Quiet,
            "fields only show what they are given" => form.widgets.iter_mut().for_each(|w| w.echoes = true),
            "the app takes back what it is given first" => twists.push(1),
            "the app takes back what it is given, every time" => twists.extend([1, 2]),
            "the person says no" => yes = false,
            _ => match line.strip_prefix("steps: ") {
                Some(json) => steps = Some(serde_json::from_str(json).unwrap()),
                None => panic!("an example says {line:?}, which no test knows"),
            },
        }
    }
    let name = form.app.name.clone();
    let desk = Desk::new(vec![form]);
    desk.person.yes.store(yes, Ordering::SeqCst);
    desk.fake.world().twists.extend(twists.into_iter().map(|n| (n, Twist::Revert(1))));
    desk.act(&name, &steps.unwrap()).text
}

#[test]
fn every_example_answers_as_written() {
    let text = std::fs::read_to_string(PATH).unwrap().replace("\r\n", "\n");
    let mut parts = text.split(OPEN);
    let mut written = parts.next().unwrap().to_owned();
    let mut wrong = Vec::new();
    let mut count = 0;
    for part in parts {
        let (example, after) = part.split_once("\n```\n").unwrap();
        let (setup, expected) = example.split_once("\n---\n").unwrap();
        let got = answer(setup);
        if got != expected {
            wrong.push(format!("{setup}\n--- written\n{expected}\n--- answered\n{got}\n"));
        }
        written += &format!("{OPEN}{setup}\n---\n{got}\n```\n{after}");
        count += 1;
    }
    assert!(count >= 8, "found {count} examples");
    if std::env::var_os("UPDATE").is_some() {
        std::fs::write(PATH, written).unwrap();
    } else {
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
