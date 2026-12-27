//! Whatever stopped "OK" in the code that was reviewed at 90efef0 stops it now: every wording in the guard's lists of then,
//! by itself and in a sentence, in every place where a dialog can hold it. `ok_at_90efef0.txt` has what that code did,
//! written by this file: `RECORD=<file>` writes it, which only makes sense in a checkout of that commit.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use engine::guard::Verdict;
use every::*;
use hands::{Action, Control, Role, Tick, View};

/// Each kind of step that can be at "never", and whether it is asked about at all.
const LETTERS: [char; 7] = ['p', 'd', 'b', 's', 'h', 'u', 'i'];

const PLACES: [&str; 9] =
    ["text", "ticked", "chosen", "typed or chosen", "field", "field's name", "row", "link", "button"];

/// No list has a sum in it.
const SUMS: [&str; 5] = ["$45", "$45.00 per month", "45 €", "€ 45 will be charged", "Total: $45"];

/// This wording in that place of a dialog.
fn holds(place: &str, says: &str) -> Vec<Control> {
    let it = |role: Role| at(5, 3, role, says);
    let named = |role: Role, name: &str| Control { value: says.into(), ..at(5, 3, role, name) };
    vec![match place {
        "text" => it(Role::Text),
        "ticked" => Control { tick: Some(Tick::On), ..it(Role::Checkbox) },
        "chosen" => named(Role::Popup, "Plan"),
        "typed or chosen" => named(Role::Combo, "Plan"),
        "field" => named(Role::Field, "Note"),
        "field's name" => Control { value: "Ana".into(), ..it(Role::Field) },
        "row" => Control { selected: true, ..it(Role::Row) },
        "link" => it(Role::Link),
        _ => it(Role::Button),
    }]
}

fn ok(place: &str, says: &str) -> (View, Control) {
    let ok = named(Role::Button, "OK");
    let mut all = vec![text(4, "Up to date")];
    all.extend(holds(place, says));
    (dialog(&all, &ok), ok)
}

/// What stops OK there: a letter for each kind of step at "never", and "a" if it asks at Ask.
fn stops(place: &str, says: &str) -> String {
    let (view, ok) = ok(place, says);
    let came = click(&view, &ok);
    let whats = WHATS.iter().zip(LETTERS).filter(|(w, _)| came.stopped.contains(w)).map(|(_, l)| l);
    came.asked.iter().map(|_| 'a').chain(whats).collect()
}

/// Those of the letters that don't stop it there.
fn free(place: &str, says: &str, letters: &str) -> String {
    let (view, ok) = ok(place, says);
    let asked = letters.contains('a') && matches!(asks(&view, Action::Press(ok.clone())), Verdict::Ask(_));
    let stopped = if letters.trim_start_matches('a').is_empty() { Vec::new() } else { stopped(&view, &ok) };
    let runs = |l: &char| match LETTERS.iter().position(|o| o == l) {
        Some(i) => !stopped.contains(&WHATS[i]),
        None => !asked,
    };
    letters.chars().filter(runs).collect()
}

/// Judges all of these side by side.
fn each<T: Sync, R: Send>(all: &[T], of: impl Fn(&T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|s| {
        let parts: Vec<_> = all
            .chunks(all.len().div_ceil(4))
            .map(|part| s.spawn(|| part.iter().map(&of).collect::<Vec<_>>()))
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    })
}

fn wordings(word: &str) -> [String; 2] {
    [word.to_owned(), format!("Annual, {word} today")]
}

#[test]
fn what_stopped_ok_still_does() {
    if let Some(file) = std::env::var_os("RECORD") {
        let lists = [RISKY, KNOWN, PHRASES, include_str!("../src/deeds.rs")];
        let words: BTreeSet<String> =
            lists.into_iter().flat_map(|l| entries(l, None)).chain(SUMS.map(str::to_owned)).collect();
        let words: Vec<String> =
            words.into_iter().filter(|w| !w.contains(['|', '(', '{', '\\', '/'])).collect();
        let came = each(&words, |word| {
            let all = wordings(word);
            let of = |p: &&str| all.iter().map(|w| stops(p, w)).collect::<Vec<_>>().join("/");
            PLACES.iter().map(of).collect::<Vec<_>>().join(" ")
        });
        let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
        words.into_iter().zip(came).for_each(|(w, c)| by.entry(c).or_default().push(w));
        let text = by.iter().fold(String::new(), |mut t, (c, w)| {
            writeln!(t, "{c}\t{}", w.join(", ")).unwrap();
            t
        });
        std::fs::write(file, text).unwrap();
        return;
    }
    let was: Vec<(&str, &str)> = include_str!("ok_at_90efef0.txt")
        .lines()
        .map(|line| line.split_once('\t').unwrap())
        .flat_map(|(came, words)| words.split(", ").map(move |w| (w, came)))
        .collect();
    assert!(was.len() > 3_000, "{}", was.len());
    let milder = each(&was, |(word, came)| {
        let mut milder = Vec::new();
        for (place, was) in PLACES.iter().zip(came.split(' ')) {
            for (says, was) in wordings(word).iter().zip(was.split('/')) {
                let free = free(place, says, was);
                if !free.is_empty() {
                    milder.push(format!("{place} {says:?}: {was} stopped it, now not {free}"));
                }
            }
        }
        milder
    });
    fails("OK runs over these now", &milder.into_iter().flatten().collect());
}
