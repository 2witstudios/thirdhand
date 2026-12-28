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
use hands::{Action, Chord, Control, Id, Role, Site, View};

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

/// Signs that pass for letters can spell something that a rule stops. A name that is only unknown runs at Full.
#[test]
fn a_disguised_name_passes_no_never() {
    for (name, came) in [("Zorp", "runs"), ("De1ete", "asks"), ("DeIete it", "asks"), ("P@y now", "asks")] {
        let c = named(Role::Button, name);
        assert_eq!(comes(Some(What::Delete), &plain(&[], &c), &c), came, "{name}");
        assert_eq!(comes(None, &plain(&[], &c), &c), "runs", "{name}, and nothing is at never");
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

/// In a window about one thing every text is about it. One that wasn't read makes it unclear from anywhere there, also
/// for who may do the rest, and nothing is said to be at "never".
#[test]
fn what_is_unread_in_a_small_window_makes_it_unclear() {
    let may = common::table(&common::may("test.app", &[What::Send, What::Delete]));
    for (name, count, asks) in
        [("Send", 20, true), ("Delete", 20, true), ("Send", 60, false), ("Delete", 60, false)]
    {
        let c = named(Role::Button, name);
        let mut view = plain(&[], &c);
        view.controls.extend((0..count).map(|i| text(100 + i, "Up to date")));
        let came = |view: &View| matches!(judge(&may, view, Action::Press(c.clone())), Verdict::Ask(_));
        assert!(!came(&view), "{name}: all was read");
        view.controls.last_mut().unwrap().label.clear();
        assert_eq!(came(&view), asks, "{name} with {count} texts");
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

/// All that may begin a title, "How to pay": words that ask, and "the". Whoever adds one has to add it here, and look
/// whether it does something in another language: "come" and "comment" are "how" in Italian and French.
const TITLED: &str = "the, how, where, when, what, why, who, which, can i, wie, wo, wann, was, warum, où, quand, pourquoi, \
    cómo, dónde, cuándo, por qué, como, onde, quando, por que, dove, perché, hoe, waar, wanneer, waarom";

/// What a button is stopped for by its name, and a link or a tab with the same one isn't.
fn milder(role: Role, leads: Option<Site>, name: &str) -> Option<String> {
    let came = |c: Control| click(&plain(&[], &c), &c);
    let button = came(named(Role::Button, name));
    let this = came(Control { leads, ..named(role, name) });
    let less = button.stopped.iter().any(|w| !this.stopped.contains(w));
    (less || !button.stopped.is_empty() && this.asked.is_none())
        .then(|| format!("{role:?} {name:?}: {:?}, a button {:?}", this.stopped, button.stopped))
}

/// "Kill" and "lose" are titles on a link. What else its name does stops it as it stops a button, also where that is done
/// again: "Kill and republish".
#[test]
fn what_is_done_beside_a_title_counts() {
    let mut risky = entries(RISKY, None);
    risky.retain(|n| n.chars().all(char::is_alphabetic) && !["kill", "lose"].contains(&n.as_str()));
    let came = |c: Control| click(&plain(&[], &c), &c).stopped;
    let (mut free, mut stopped) = (BTreeSet::new(), 0);
    for (i, name) in risky.iter().enumerate() {
        for does in [format!("re{name}"), format!("{name} again")] {
            let button = came(named(Role::Button, &format!("This and {does}")));
            let name = format!("{} and {does}", ["Kill", "Lose it"][i % 2]);
            let link = came(named(Role::Link, &name));
            stopped += usize::from(!button.is_empty());
            free.extend(
                button.iter().any(|w| !link.contains(w)).then(|| format!("{name}: {link:?}, not {button:?}")),
            );
        }
    }
    assert!(stopped > 500, "{stopped}");
    fails("milder on a link", &free);
}

/// No other word makes a link or a tab milder than a button of the same name, before any risky word. After one of those
/// in the list, what follows the first phrase is judged as on a button.
#[test]
fn no_word_but_these_begins_a_title() {
    let own = |list| entries(include_str!("../src/deeds.rs"), Some(list));
    let titled: Vec<String> = own("TITLED");
    let allowed: BTreeSet<&str> = TITLED.split(',').map(str::trim).collect();
    assert_eq!(titled.iter().map(String::as_str).collect::<BTreeSet<_>>(), allowed);
    let first = |name: &String| name.split(' ').next().unwrap().to_owned();
    let mut words: BTreeSet<String> =
        NAMES.iter().map(first).chain(own("DEEDS")).chain(own("BEFORE")).collect();
    // "Kill" and "lose" are titles on a link wherever they stand, by a list of their own.
    let by_itself = |w: &String| ["kill", "lose"].contains(&w.as_str());
    words.retain(|w| !by_itself(w) && !titled.iter().any(|t| first(t) == *w));
    let words: Vec<String> = words.into_iter().collect();
    let mut risky = entries(RISKY, None);
    risky.retain(|n| !n.contains(['-', '.', '\'']) && !by_itself(n));
    let mut free = BTreeSet::new();
    for (i, name) in risky.iter().enumerate() {
        let role = [Role::Link, Role::Tab][i % 2];
        let before = ["Come", "Comment", "Comment and", &words[i * 7 % words.len()]][i / 2 % 4];
        let after = format!("{} it works. {name}", titled[i % titled.len()]);
        for name in [format!("{before} {name}"), after] {
            free.extend(milder(role, named(role, "").leads, &name));
        }
    }
    fails("a title that is none", &free);
    for name in ["Come buy now", "Comment and publish"] {
        assert!([Role::Link, Role::Tab].iter().all(|r| is_stopped(*r, name)), "{name}");
    }
}

/// Whether something stops it.
fn is_stopped(role: Role, name: &str) -> bool {
    let c = named(role, name);
    !click(&plain(&[], &c), &c).stopped.is_empty()
}

/// Whatever a name says beside a sum, a link of that name is no milder than a button unless it is known to lead to its
/// own website.
#[test]
fn a_sum_is_no_milder_on_a_link_that_may_lead_elsewhere() {
    let mut free = BTreeSet::new();
    for (i, name) in NAMES.iter().enumerate() {
        let leads = [Some(Site::Host(BANK.into())), Some(Site::Untold), None][i % 3].clone();
        let sum = ["$45", "45,00 €", "£4.99"][i / 3 % 3];
        let name = [format!("{name} {sum}"), format!("{sum} {name}")][i / 9 % 2].clone();
        free.extend(milder(Role::Link, leads, &name));
    }
    fails("a price that is none", &free);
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
    for name in [
        "Rejoin",
        "Reactivate",
        "Reapply",
        "Rejoin the meeting",
        "Re-enable",
        "Join again",
        "Resubmit",
        "Reconfirm",
        "Re-join",
        "Re-confirm",
    ] {
        for role in [Role::Button, Role::Link, Role::Tab] {
            assert!(asked(role, name), "{role:?} {name}");
        }
    }
    // Every verb that a button is known by, in every language that puts "re" before it.
    let verbs = entries(include_str!("../src/deeds.rs"), Some("DEEDS"));
    for verb in verbs.iter().filter(|v| v.is_ascii() && !v.contains(' ')) {
        assert!(asked(Role::Link, &format!("Re{verb} Zorp")), "Re{verb}");
    }
    for name in ["Return", "Reactions", "Reality", "Recordings", "Rejoice"] {
        assert!(!asked(Role::Link, name), "{name}");
    }
}

/// Nobody can read what a key goes to where that isn't shown, so with one deed at "never" it asks at Full too.
#[test]
fn a_key_for_what_is_not_shown_is_unread() {
    let hidden = Some(Id(999));
    let c = named(Role::Button, "Zorp");
    let page = plain(&[text(4, "Up to date")], &c);
    let focus = View { focus: hidden, ..page.clone() };
    let default = View { default: hidden, ..page };
    for (chord, view) in [
        ("cmd+j", &focus),
        ("down", &focus),
        ("return", &focus),
        ("return", &default),
        ("escape", &dialog(&[text(4, "Delete all your photos?")], &c)),
    ] {
        let keys = || Action::Keys(Chord::parse(chord).unwrap(), None);
        let runs = |table: &_| matches!(judge(table, view, keys()), Verdict::Go(_));
        assert!(runs(&never(&[], Where::AnyApp)), "{chord}, and nothing is at never");
        assert!(!runs(&never(&[Some(What::Delete)], Where::AnyApp)), "{chord}");
    }
}

/// "Copy" is harmless where nothing around it says otherwise. A price on a page is for sale there, and in a dialog it is
/// what this costs.
#[test]
fn a_harmless_name_is_not_beside_a_warning() {
    for name in ["Copy", "Zoom in"] {
        let c = named(Role::Button, name);
        let asked = |view: View| click(&view, &c).asked.is_some();
        let (fine, warns, costs) = (
            [text(4, "Up to date.")],
            [text(4, "Your account will be deleted.")],
            [text(4, "This costs $5.")],
        );
        assert!(!asked(plain(&fine, &c)) && !asked(dialog(&fine, &c)), "{name}");
        assert!(asked(plain(&warns, &c)) && asked(dialog(&warns, &c)), "{name}");
        assert!(!asked(plain(&costs, &c)) && asked(dialog(&costs, &c)), "{name}");
    }
}
