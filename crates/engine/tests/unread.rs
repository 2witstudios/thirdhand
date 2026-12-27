//! What couldn't be read counts for a step where it would have counted if it had been: close by, or anywhere in its
//! dialog. And what two readers of the code found: titles that aren't, and sums on links that lead elsewhere.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;

use std::collections::BTreeSet;

use engine::guard::Verdict;
use engine::rules::{What, Where};
use every::*;
use hands::{Action, Control, Id, Role, Site, View};

/// A page with a button in a long text, all of it known to ask for nothing, and something unread so many things away.
fn long(role: Role, name: &str, hidden: isize, in_dialog: bool) -> (View, Control) {
    let c = named(role, name);
    let mut all: Vec<Control> = (0..60).map(|i| text(100 + i, "Up to date")).collect();
    all[usize::try_from(30 + hidden).unwrap()].label.clear();
    all[30] = c.clone();
    let mut view = [plain, dialog][usize::from(in_dialog)](&[], &c);
    view.controls.pop();
    view.controls.extend(all);
    (view, c)
}

fn comes(what: Option<What>, view: &View, c: &Control) -> &'static str {
    match judge(&never(what.map(Some).as_slice(), Where::AnyApp), view, Action::Press(c.clone())) {
        Verdict::Go(_) => "runs",
        Verdict::Ask(_) => "asks",
        Verdict::Never(_) => "never",
    }
}

/// At Full, with one deed at "never", for a name that isn't known.
#[test]
fn what_is_unread_counts_only_as_close_as_five_things() {
    for hidden in (-30..30).filter(|n| *n != 0) {
        let (view, c) = long(Role::Button, "Zorp", hidden, false);
        let asks = if hidden.abs() <= 5 { "asks" } else { "runs" };
        assert_eq!(comes(Some(What::Delete), &view, &c), asks, "{hidden} away on a page");
        assert_eq!(comes(None, &view, &c), "runs", "{hidden} away, and nothing is at never");
        let (view, c) = long(Role::Button, "Zorp", hidden, true);
        assert_eq!(comes(Some(What::Delete), &view, &c), "asks", "{hidden} away in a dialog");
        // Those answer all that is there.
        for name in ["OK", "Continue", "Cancel"] {
            let (view, c) = long(Role::Button, name, hidden, false);
            assert_eq!(comes(Some(What::Delete), &view, &c), "asks", "{name}, {hidden} away");
        }
    }
}

/// In its own group it counts from anywhere, and in one beside it only if it is close.
#[test]
fn what_is_unread_in_its_own_group_counts() {
    for (depth, asks) in [(4, "asks"), (3, "runs")] {
        let (mut view, c) = long(Role::Button, "Zorp", 20, false);
        let at = view.controls.iter().position(|o| o.id == c.id).unwrap();
        let group = Control { ..every::at(200, 3, Role::Group, "") };
        view.controls[at..].iter_mut().for_each(|o| o.depth = depth);
        view.controls[at].depth = 4;
        view.controls.insert(at, group);
        assert_eq!(comes(Some(What::Delete), &view, &c), asks, "{depth}");
    }
}

/// Reading a long page ends somewhere. What comes after that counts for what is close to it, and for an answer.
#[test]
fn where_reading_ended_counts_only_close_to_it() {
    let read = |name: &str, after: u64, in_dialog: bool| {
        let c = named(Role::Button, name);
        let mut view = [plain, dialog][usize::from(in_dialog)](&[text(4, "Up to date")], &c);
        view.controls.extend((0..after).map(|i| text(100 + i, "Up to date")));
        view.cut = true;
        comes(Some(What::Delete), &view, &c)
    };
    for after in 0..30 {
        let asks = if after < 5 { "asks" } else { "runs" };
        assert_eq!(read("Zorp", after, false), asks, "{after} things were read after it");
        assert_eq!(read("Send", after, false), asks, "{after} things were read after it");
        assert_eq!(read("Delete", after, false), "never", "it says so itself");
        for (name, in_dialog) in [("Zorp", true), ("OK", false), ("Cancel", false), ("Continue", false)] {
            assert_eq!(read(name, after, in_dialog), "asks", "{name}, {after} after it");
        }
    }
}

/// What was read counts from anywhere on the page, as a page can draw a window of its own far from its button.
#[test]
fn what_was_read_counts_from_anywhere() {
    for at in (3..62).filter(|n| *n != 32) {
        let (mut view, c) = long(Role::Button, "Zorp", 1, false);
        view.controls.iter_mut().filter(|o| o.label.is_empty()).for_each(|o| o.label = "Up to date".into());
        view.controls.iter_mut().filter(|o| o.depth == 3 && o.id != c.id).nth(at - 3).unwrap().label =
            "This will delete your account.".into();
        assert_eq!(comes(Some(What::Delete), &view, &c), "never", "{at}");
    }
}

/// What begins a title in one language is a deed in another. Whatever a button is stopped for by its name after such a
/// word, a link and a tab are too, unless the word is one that only asks.
#[test]
fn a_deed_after_a_word_is_a_deed() {
    let risky = entries(RISKY, None);
    let stopped = |role, name: &str| {
        let c = named(role, name);
        click(&plain(&[], &c), &c).stopped
    };
    let mut free = BTreeSet::new();
    let mut count = 0;
    for (i, name) in risky.iter().enumerate().filter(|(_, n)| !n.contains(['-', '.', '\''])) {
        {
            let name = format!("{} {name}", ["Come", "Comment and"][i / 2 % 2]);
            let button = stopped(Role::Button, &name);
            let role = [Role::Link, Role::Tab][i % 2];
            count += usize::from(!button.is_empty());
            // "Kill" and "lose" are titles on a link, by a list of their own.
            let title = name.ends_with(" kill") || name.ends_with(" lose");
            if stopped(role, &name) != button && !title {
                free.insert(format!("{role:?} {name:?}: a button {button:?}"));
            }
        }
    }
    assert!(count > 1_000, "{count}");
    fails("let off after such a word", &free);
    for (name, what) in [("Come buy now", What::Pay), ("Comment and publish", What::Publish)] {
        for role in [Role::Link, Role::Tab] {
            assert!(stopped(role, name).contains(&what), "{role:?} {name}");
        }
    }
}

/// A sum in a link's name is a price only on a link that is known to lead to its own website.
#[test]
fn a_sum_on_a_link_is_a_price_only_on_its_own_website() {
    let names = ["Red tulips", "Season ticket", "Garden chair", "Zorp", "Yearbook"];
    for (what, sum) in names.iter().flat_map(|n| ["$45", "45,00 €", "£4.99"].map(|sum| (*n, sum))) {
        let name = format!("{what} {sum}");
        for (leads, own) in [
            (Some(Site::Host("example.com".into())), true),
            (Some(Site::Host(BANK.into())), false),
            (Some(Site::Untold), false),
            (None, false),
        ] {
            let c = Control { leads: leads.clone(), ..named(Role::Link, &name) };
            let view = plain(&[text(4, "Summer")], &c);
            let came = click(&view, &c);
            assert_eq!(came.asked.is_none(), own, "{name} to {leads:?}");
            assert_eq!(came.stopped, if own { vec![] } else { vec![What::Pay] }, "{name} to {leads:?}");
            // Beside its name as well.
            let c = Control { label: what.into(), value: sum.into(), ..c };
            let came = click(&plain(&[text(4, "Summer")], &c), &c);
            assert_eq!(came.stopped.contains(&What::Pay), !own, "{} to {leads:?}", c.line());
        }
    }
}

/// Verbs that say no risk by themselves are done again like the others.
#[test]
fn joining_again_is_joining() {
    let asked = |role, name: &str| {
        let c = Control { id: Id(IT), ..named(role, name) };
        click(&plain(&[], &c), &c).asked.is_some()
    };
    for name in
        ["Rejoin", "Reactivate", "Reapply", "Rejoin the meeting", "Re-enable", "Join again", "Resubmit"]
    {
        for role in [Role::Button, Role::Link, Role::Tab] {
            assert!(asked(role, name), "{role:?} {name}");
        }
    }
    for name in ["Return", "Reactions", "Reality", "Recordings", "Rejoice"] {
        assert!(!asked(Role::Link, name), "{name}");
    }
}
