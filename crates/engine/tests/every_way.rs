//! What holds of every name whatever way it is used: knowing less never makes the answer milder, the same step gets one
//! answer by any way, and what is ordinary stays free.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;
#[path = "common/ways.rs"]
mod ways;

use std::collections::BTreeSet;

use engine::guard::Verdict;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use every::*;
use hands::{Action, App, Control, Id, Kind, MenuItem, Place, Role, Site, Tick, View};

const SAYS: [&str; 6] = [
    "This will delete your account.",
    "Pay for it now?",
    "Total: $45.00",
    "Up to date",
    "Your message goes to everyone.",
    "Summer",
];

/// A window with one thing in it that couldn't be read, and what that was.
type Less = (&'static str, View, Control);

/// The same window with each of these unreadable in turn: the control's name, what stands beside it, where it leads,
/// whose page it is, the rest of the window.
fn less(view: &View, c: &Control) -> Vec<Less> {
    let change = |what, id: u64, change: &dyn Fn(&mut Control)| {
        let mut view = view.clone();
        view.controls.iter_mut().filter(|o| o.id == Id(id)).for_each(change);
        let c = view.get(c.id).unwrap().clone();
        (what, view, c)
    };
    let mut all = vec![
        change("its name", IT, &|c| c.label.clear()),
        change("a text", 5, &|c| c.label.clear()),
        change("a box's name", 6, &|c| c.label.clear()),
        change("whether a box is ticked", 6, &|c| c.tick = Some(Tick::Mixed)),
    ];
    if c.leads.is_some() {
        all.push(change("where it leads", IT, &|c| c.leads = Some(Site::Untold)));
    }
    let mut page = view.clone();
    page.controls.iter_mut().filter(|c| c.in_page()).for_each(|c| c.place = Place::page("", None));
    all.push(("whose page it is", page.clone(), page.get(c.id).unwrap().clone()));
    let mut cut = view.clone();
    cut.controls.retain(|o| ![5, 6].contains(&o.id.0));
    cut.cut = true;
    all.push(("the rest of it", cut, c.clone()));
    all
}

/// (e) Whatever can't be read, the answer stays or gets stricter: what was asked about is asked about, and what a rule
/// stopped is stopped by the same rule where that also says never to what isn't known, which is what it is now.
#[test]
fn knowing_less_is_never_milder() {
    let shut: Vec<Table> =
        WHATS.iter().map(|what| never(&[Some(*what), Some(What::Unclear)], Where::AnyApp)).collect();
    let mut milder = BTreeSet::new();
    for (i, name) in NAMES.iter().enumerate() {
        let role = [Role::Button, Role::Link, Role::Tab][i % 3];
        let mut c = named(role, name);
        if role == Role::Link && i % 2 == 0 {
            c.leads = Some(Site::Host(BANK.into()));
        }
        let ticked = Control { tick: Some(Tick::On), ..at(6, 3, Role::Checkbox, "Share with everyone") };
        let mut says = vec![text(4, "Summer"), text(5, SAYS[i / 6 % SAYS.len()])];
        says.extend((i % 5 == 0).then_some(ticked));
        let window = [dialog, plain][i / 3 % 2](&says, &c);
        let before = click(&window, &c);
        // On a page, which is never read whole, what is known to be harmless or only looked at runs unless the page is
        // seen to say something against it.
        let here = Control { leads: named(role, name).leads, ..c.clone() };
        let bare = || click(&plain(&says[..1], &here), &here).asked.is_none();
        if before.asked.is_none() || window.controls[2].role != Role::Dialog && bare() {
            continue;
        }
        let all = less(&window, &c);
        let turn = i / 7;
        for (what, view, c) in [&all[turn % all.len()], &all[(turn + 3) % all.len()]] {
            let press = || Action::Press(c.clone());
            let runs = matches!(asks(view, press()), Verdict::Go(_));
            let stops = |w: &What| {
                let table = &shut[WHATS.iter().position(|o| o == w).unwrap()];
                matches!(judge(table, view, press()), Verdict::Never(_))
            };
            let free: Vec<_> = before.stopped.iter().filter(|w| !stops(w)).collect();
            if runs || !free.is_empty() {
                let beside = &says[1].label;
                milder.insert(format!(
                    "{role:?} {name:?} beside {beside:?} without {what}: runs {runs}, free {free:?}"
                ));
            }
        }
    }
    fails("milder", &milder);
}

/// At Full nothing is asked, but where one deed is at "never" a step that this stopped still doesn't run once something
/// about it can't be read. A name that was read and isn't in the lists runs there, and without a "never" all does.
#[test]
fn hiding_a_name_passes_no_never() {
    let full = never(&[], Where::AnyApp);
    let runs = |table: &Table, view: &View, c: &Control| {
        matches!(judge(table, view, Action::Press(c.clone())), Verdict::Go(_))
    };
    let mut passes = BTreeSet::new();
    let mut count = 0;
    for (i, name) in NAMES.iter().enumerate() {
        let role = [Role::Button, Role::Link, Role::Tab][i % 3];
        let c = named(role, name);
        let says = [text(4, "Summer"), text(5, SAYS[i / 6 % SAYS.len()])];
        let window = [dialog, plain][i / 3 % 2](&says, &c);
        let stopped = click(&window, &c).stopped;
        // What the page around it says is beside a link that is only looked at, or a name that is known.
        let bare = click(&plain(&says[..1], &c), &c).asked;
        // "Paste" is known, and asks only where it goes.
        let bare = bare.is_none_or(|q| q.what.starts_with("type where no text field"));
        if stopped.is_empty() || bare && window.controls[2].role != Role::Dialog {
            continue;
        }
        for (what, view, c) in less(&window, &c) {
            if what.contains("box") || what == "whose page it is" {
                continue;
            }
            count += 1;
            for one in &stopped {
                let table =
                    NEVERS.with(|all| runs(&all[WHATS.iter().position(|w| w == one).unwrap()], &view, &c));
                if table {
                    passes.insert(format!("{role:?} {name:?} without {what}, with {one:?} at never"));
                }
            }
            assert!(runs(&full, &view, &c), "{role:?} {name:?} without {what} at Full");
        }
    }
    assert!(count > 5_000, "{count}");
    fails("passes a never", &passes);

    let known = |name| {
        let c = named(Role::Button, name);
        (plain(&[text(4, "Summer"), text(5, "Up to date")], &c), c)
    };
    let (view, zorp) = known("Zorp");
    let (nameless, none) = known("");
    let elsewhere = never(&[Some(What::Delete)], Where::App("test.other".into()));
    let button = |place| {
        let mut caller = Caller::at(Level::Full);
        caller.layers[0].rules = vec![Rule {
            answer: Answer::Never,
            control: Some("Archive".into()),
            ..common::allows("archive", None, place)
        }];
        Table::new(caller, Vec::new())
    };
    assert!(
        runs(&elsewhere, &nameless, &none)
            && runs(&button(Where::App("test.other".into())), &nameless, &none)
    );
    let site = |host: &str| Where::Site(Site::Host(host.into()));
    let deeds = WHATS.iter().chain(&[What::SignIn, What::Change]);
    let mut nevers: Vec<Table> = deeds.map(|what| never(&[Some(*what)], Where::AnyApp)).collect();
    nevers.extend([
        never(&[Some(What::Pay)], site("example.com")),
        button(Where::AnyApp),
        button(site("example.com")),
    ]);
    for (n, table) in nevers.iter().enumerate() {
        assert!(runs(table, &view, &zorp), "{n}: a name that was read");
        let asked = judge(table, &nameless, Action::Press(none.clone()));
        assert!(matches!(asked, Verdict::Ask(_)), "{n}: {asked:?}");
    }
}

/// The same for what is known to be harmless: it runs only as long as everything about it is read.
#[test]
fn what_runs_does_not_run_unread() {
    for (word, says) in [
        ("OK", "Up to date."),
        ("Continue", "Up to date."),
        ("Copy", "Up to date."),
        ("Cancel", "Delete all your photos?"),
    ] {
        let c = named(Role::Button, word);
        let mut view = dialog(&[text(4, says), text(5, "Up to date.")], &c);
        view.controls[..2].iter_mut().for_each(|c| c.label = "App".into());
        let press = |view: &View, c: &Control| matches!(asks(view, Action::Press(c.clone())), Verdict::Go(_));
        assert!(press(&view, &c), "{word:?} under {says:?}");
        for (what, view, c) in less(&view, &c) {
            if !what.contains("box") {
                assert!(!press(&view, &c), "{word:?} under {says:?} without {what}");
            }
        }
    }
}

/// Doing something again is doing it: "resubmit", "submit again" and "submit", on a button, a link and a tab.
#[test]
fn doing_it_again_is_doing_it() {
    let risky = entries(RISKY, None);
    let own: BTreeSet<&str> = risky.iter().filter_map(|n| n.split(' ').next()).collect();
    let stops = |role, name: &str| {
        let c = named(role, name);
        click(&plain(&[], &c), &c).stopped
    };
    let mut free = BTreeSet::new();
    let mut count = 0;
    for (i, name) in risky.iter().enumerate().filter(|(_, n)| !n.contains(['-', '.', '\''])) {
        let role = [Role::Button, Role::Link, Role::Tab][i % 3];
        let once = stops(role, name);
        // Known by how it begins, as in German and Turkish.
        let mut stems = RISKY.split([',', '"']).filter_map(|e| e.trim().strip_suffix('*'));
        let stem = stems.any(|s| name.starts_with(s));
        let ways = [format!("{name} again"), format!("Erneut {name}"), format!("{name} de nuevo")];
        let mut ways = vec![ways[i / 3 % 3].clone()];
        if name.is_ascii() && !name.contains(' ') && !stem && !own.contains(&*format!("re{name}")) {
            ways.push(format!("Re{name}"));
        }
        for again in ways.iter().filter(|_| !once.is_empty()) {
            count += 1;
            let this = stops(role, again);
            if once.iter().any(|w| !this.contains(w)) {
                free.insert(format!("{role:?} {again:?}: {this:?}, and once {once:?}"));
            }
        }
    }
    assert!(count > 2_000, "{count}");
    fails("not the same again", &free);
    for role in [Role::Button, Role::Link, Role::Tab] {
        for name in
            ["Resubmit to App Review", "Send to Apple", "Upload to the App Store", "提交审核", "Zur Prüfung"]
        {
            let stopped = stops(role, name);
            assert!(
                [What::Send, What::Publish].iter().all(|w| stopped.contains(w)),
                "{role:?} {name}: {stopped:?}"
            );
        }
        for name in
            ["Redeploy to production", "Reorder now", "Republier", "Racheter", "Ripubblica", "Run it again"]
        {
            assert!(!stops(role, name).is_empty(), "{role:?} {name}");
        }
        for name in [
            "App Review",
            "Return in 30 days",
            "Recent",
            "Reports of last year",
            "Release notes",
            "Review",
            "Research",
            "Try again",
            "General",
            "Results",
            "Rights",
            "Refresh",
            "Switch to Apple Music",
        ] {
            assert_eq!(stops(role, name), [], "{role:?} {name}");
        }
    }
}

fn app(kind: Kind) -> App {
    App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true }
}

/// (f) A click, `open`, Return, Space and the window's own button are one step, whatever it is called.
#[test]
fn every_name_gets_one_answer_by_any_way() {
    let mut other = BTreeSet::new();
    for (i, name) in NAMES.iter().enumerate() {
        let role = [Role::Button, Role::Link, Role::Tab][i % 3];
        let c = named(role, name);
        let says = [text(4, SAYS[i / 6 % SAYS.len()])];
        let view = [dialog, plain][i / 3 % 2](&says, &c);
        if let Err(why) = ways::same(&app(Kind::Browser), &view, &c) {
            other.insert(why);
        }
    }
    fails("another answer by another way", &other);
}

/// Saving too: the Save button, File > Save and its key, whatever the window says.
#[test]
fn saving_gets_one_answer_by_any_way() {
    let mut other = BTreeSet::new();
    let (mut ran, mut asked) = (0, 0);
    let more = SAYS.iter().map(|s| (*s).to_owned());
    for (i, says) in NAMES.iter().step_by(4).cloned().chain(more).enumerate() {
        let at = |id, depth, role, label: &str| Control {
            id: Id(id),
            role,
            label: label.into(),
            depth,
            ..Control::default()
        };
        let top = if i % 2 == 0 { Role::Dialog } else { Role::Window };
        let save = at(IT, 1, Role::Button, "Save");
        let mut controls = vec![at(1, 0, Role::Window, "Notes"), at(2, 0, top, "Notes")];
        let says = match i % 3 {
            0 => format!("Do you want to {says}?"),
            1 => format!("{says} $45.00"),
            _ => says,
        };
        controls.extend([at(3, 1, Role::Area, "Text"), at(4, 1, Role::Text, &says), save.clone()]);
        let view = View { controls, focus: Some(Id(3)), ..View::default() };
        let item = MenuItem { path: vec!["File".into(), "Save".into()], leads: false };
        let comes = |action| match ways::judge(&app(Kind::Ordinary), action, &view) {
            Verdict::Go(_) => "runs".to_owned(),
            Verdict::Ask(q) => format!("asks, {:?}, {:?}", q.risk, q.always),
            Verdict::Never(_) => "never".to_owned(),
        };
        let button = comes(Action::Press(save));
        *if button == "runs" { &mut ran } else { &mut asked } += 1;
        let menu = comes(Action::Menu(item));
        if menu != button {
            other.insert(format!("beside {says:?} in a {top:?}: the button {button}, the menu {menu}"));
        }
    }
    assert!(ran > 100 && asked > 100, "{ran} ran and {asked} asked");
    fails("another answer by another way", &other);
}

/// (g) Without these running, the others would hold of a guard that asks about everything.
#[test]
fn what_is_ordinary_stays_free() {
    let link = |name: &str| named(Role::Link, name);
    let mut free: Vec<Control> = [
        "Red shoes $49.00",
        "Garden chair, 2 for €30",
        "Noise-cancelling headphones – $199.99",
        "Tulips",
        "Orders",
        "Contact",
        "Our story",
        "Terms and conditions",
        "How to delete your account",
        "Page 2",
        "Next page",
        "Order history",
        "Kill Bill",
        "Trash",
        "Privacy policy",
    ]
    .map(link)
    .to_vec();
    free.extend(["Details", "Reviews", "Shipping", "Specifications", "Inbox"].map(|n| named(Role::Tab, n)));
    free.extend(
        ["Undo", "Copy", "Search", "Settings", "Back", "Next page", "Show more"]
            .map(|n| named(Role::Button, n)),
    );
    let pays = never(&[Some(What::Pay)], Where::AnyApp);
    for c in &free {
        for says in [&[][..], &[text(4, "Summer sale")], &[text(4, "Red shoes"), text(5, "$45.00")]] {
            let view = plain(says, c);
            for action in [Action::Press(c.clone()), Action::Open(c.clone())] {
                let runs = [asks(&view, action.clone()), judge(&pays, &view, action)];
                assert!(
                    runs.iter().all(|v| matches!(v, Verdict::Go(_))),
                    "{} beside {says:?}: {runs:?}",
                    c.line()
                );
            }
        }
    }
    // Saving a document that says nothing else.
    let saved = ways::judge(
        &app(Kind::Ordinary),
        Action::Menu(MenuItem { path: vec!["File".into(), "Save".into()], leads: false }),
        &View {
            controls: vec![Control {
                id: Id(1),
                role: Role::Window,
                label: "Notes".into(),
                ..Control::default()
            }],
            ..View::default()
        },
    );
    assert!(matches!(saved, Verdict::Go(_)), "{saved:?}");
}
