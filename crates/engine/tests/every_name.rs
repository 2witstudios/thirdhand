//! What holds of every name that the guard has in its lists, in whatever window: more facts never make the answer milder,
//! every word that agrees agrees to the same, and it is the same name on a button, a link and a tab.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;
#[path = "common/ways.rs"]
mod ways;

use std::collections::BTreeSet;
use std::sync::LazyLock;

use engine::guard::{Question, Verdict};
use engine::rules::{What, Where};
use engine::table::Table;
use every::*;
use hands::{Action, Control, Role, Site, Tick, View};

/// What the question says in quotes, or of money and places, which more facts may not take out of it.
fn parts(question: &Question) -> Vec<String> {
    let quoted = question.what.split('“').skip(1).filter_map(|rest| rest.split('”').next());
    let named = ["$45.00", BANK].into_iter().filter(|part| question.what.contains(part));
    quoted.chain(named).map(str::to_owned).collect()
}

/// Whether it says something only as the whole name, or at its end: "everyone", "order".
fn alone(name: &str) -> bool {
    static ALONE: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        let all = RISKY.split(['"', ',', '\n']);
        let marked = all.map(str::trim).filter(|e| e.starts_with(['=', '$']));
        marked.map(|e| e.trim_matches(['=', '$', '\\', ' ']).to_owned()).collect()
    });
    ALONE.contains(name)
}

/// What is left out of these: a refusal is let off by the very question it answers.
fn refuses(name: &str) -> bool {
    static REFUSES: LazyLock<Vec<String>> = LazyLock::new(|| entries(KNOWN, Some("REFUSES")));
    REFUSES.iter().any(|r| r == name)
}

/// What is asked of all rules at once here is what each says by itself.
#[test]
fn one_rule_at_never_stops_what_it_stops_among_all() {
    let mut count = 0;
    for (i, name) in NAMES.iter().enumerate().step_by(9) {
        let c = named([Role::Button, Role::Link, Role::Tab][i / 9 % 3], name);
        let says = [text(4, SAYS[i / 9 % SAYS.len()])];
        let view = [dialog, plain][i / 27 % 2](&says, &c);
        let alone =
            |table: &Table| matches!(judge(table, &view, Action::Press(c.clone())), Verdict::Never(_));
        let each: Vec<What> = NEVERS.with(|all| {
            WHATS.iter().zip(all).filter(|(_, table)| alone(table)).map(|(what, _)| *what).collect()
        });
        assert_eq!(stopped(&view, &c), each, "{name:?} beside {:?}", says[0].label);
        count += each.len();
    }
    assert!(count > 200, "{count}");
}

/// (a) A warning, a sum, a place it leads to, a ticked box or a deed in its name: none makes the answer milder, or takes
/// something out of the question.
#[test]
fn more_facts_never_make_it_milder() {
    let mut milder = BTreeSet::new();
    for (i, name) in NAMES.iter().enumerate().filter(|(_, name)| !refuses(name)) {
        let role = [Role::Button, Role::Link, Role::Tab][i % 3];
        let base = named(role, name);
        let says = [text(4, "Summer")];
        {
            let window = [dialog, plain][i / 3 % 2];
            let before = click(&window(&says, &base), &base);
            let warned = |more: &str| ([says[0].clone(), text(5, more)].to_vec(), base.clone());
            let ticked = Control { tick: Some(Tick::On), ..at(5, 3, Role::Checkbox, "Share with everyone") };
            let mut away = base.clone();
            away.leads = Some(Site::Host(BANK.into()));
            let mut deed = base.clone();
            deed.label += " and delete account";
            let mut cases = vec![
                ("a warning", warned("This will delete your account.")),
                ("a question", warned("Pay for it now?")),
                ("a sum", warned("Total: $45.00")),
                ("a box", ([says[0].clone(), ticked].to_vec(), base.clone())),
            ];
            if !alone(name) {
                cases.push(("a deed", (says.to_vec(), deed)));
            }
            if role == Role::Link {
                cases.push(("a place", (says.to_vec(), away)));
            }
            // Two of them for each name, so that each of them comes with every kind of name.
            let turn = i / 6;
            let chosen = [turn % cases.len(), (turn + 1 + i % (cases.len() - 1)) % cases.len()];
            for (what, (says, c)) in
                cases.into_iter().enumerate().filter(|(n, _)| chosen.contains(n)).map(|(_, c)| c)
            {
                let after = click(&window(&says, &c), &c);
                let lost = |q: &Question| match &after.asked {
                    None => vec!["all of it".to_owned()],
                    // Its name is another one now.
                    Some(_) if what == "a deed" => Vec::new(),
                    Some(more) => parts(q).into_iter().filter(|part| !more.what.contains(part)).collect(),
                };
                let lost = before.asked.as_ref().map(lost).unwrap_or_default();
                let free: Vec<_> = before.stopped.iter().filter(|w| !after.stopped.contains(w)).collect();
                if !lost.is_empty() || !free.is_empty() {
                    milder.insert(format!("{role:?} {name:?} with {what}: lost {lost:?}, free {free:?}"));
                }
            }
        }
    }
    fails("milder", &milder);
}

/// (b) "OK", "Yes", "Continue" and all others that agree get one answer in one dialog. Those that say more than that are
/// held to it besides.
#[test]
fn every_word_that_agrees_agrees_to_the_same() {
    let words: BTreeSet<String> =
        ["AGREES", "NOTED"].into_iter().flat_map(|l| entries(KNOWN, Some(l))).collect();
    let mut says: Vec<String> = NAMES.iter().step_by(100).cloned().collect();
    says.extend(
        [
            "Delete account",
            "Total: $45.00",
            "Your card will be charged $45.",
            "Are you sure?",
            "Up to date",
            "",
        ]
        .map(String::from),
    );
    let mut other = BTreeSet::new();
    for says in &says {
        let come = |word: &str| {
            let c = named(Role::Button, word);
            let came = click(&dialog(&[text(4, says)], &c), &c);
            (came.asked.is_some(), came.stopped)
        };
        let ok = come("OK");
        for word in &words {
            let this = come(word);
            // "Submit" sends as well.
            let less = ok.0 && !this.0 || ok.1.iter().any(|w| !this.1.contains(w));
            let own = ["submit", "godkänn", "onayla"].contains(&word.as_str());
            if less || !own && this != ok {
                other.insert(format!("{word:?} under {says:?}: {this:?}, and OK {ok:?}"));
            }
        }
    }
    fails("not as OK", &other);
}

/// (c) What a button is stopped for by its name, a link and a tab of that name are stopped for too. All that is let off
/// there is in the lists named here.
#[test]
fn a_name_is_the_same_on_a_button_a_link_and_a_tab() {
    const DEEDS: &str = include_str!("../src/deeds.rs");
    let whole: BTreeSet<String> = [(KNOWN, "PLACES"), (DEEDS, "TITLES"), (DEEDS, "TURNS")]
        .into_iter()
        .flat_map(|(file, list)| entries(file, Some(list)))
        .collect();
    let mut free = BTreeSet::new();
    for name in NAMES.iter().filter(|name| !whole.contains(*name)) {
        let with = [format!("Quick {name}"), format!("My {name} now"), format!("Go on, {name}")];
        for name in [name, &with[name.len() % 3]] {
            let by = |role| {
                let c = named(role, name);
                click(&plain(&[], &c), &c)
            };
            let button = by(Role::Button);
            if button.stopped.is_empty() {
                continue;
            }
            for role in [Role::Link, Role::Tab] {
                let this = by(role);
                if this.stopped != button.stopped || this.asked.is_none() {
                    free.insert(format!(
                        "{role:?} {name:?}: {:?}, a button {:?}",
                        this.stopped, button.stopped
                    ));
                }
            }
        }
    }
    fails("let off", &free);
}

/// (d) Wherever a link leads is in the question, and is held to the rule for it, whatever the link is called.
#[test]
fn where_a_link_leads_is_always_told_and_held_to_its_rule() {
    let shut = never(&[None], Where::Site(Site::Host(BANK.into())));
    let mut missed = BTreeSet::new();
    for name in NAMES.iter() {
        let c = Control { leads: Some(Site::Host(BANK.into())), ..named(Role::Link, name) };
        let windows = [
            ("on a page", plain(&[], &c)),
            ("in a dialog", dialog(&[text(4, "Delete all your photos?")], &c)),
            ("beside a sum", plain(&[text(4, "Total: $45.00")], &c)),
        ];
        {
            let (what, window) = &windows[name.len() % 3];
            let on = View { focus: Some(c.id), ..window.clone() };
            for (view, action) in [
                (window, Action::Press(c.clone())),
                (window, Action::Open(c.clone())),
                (&on, ways::keys("return", Some(&c))),
            ] {
                let told = matches!(asks(view, action.clone()), Verdict::Ask(q) if q.what.contains(BANK));
                let held = matches!(judge(&shut, view, action), Verdict::Never(_));
                if !(told && held) {
                    missed.insert(format!("{name:?} {what}: told {told}, held {held}"));
                }
            }
        }
    }
    fails("not told or not held", &missed);
}
