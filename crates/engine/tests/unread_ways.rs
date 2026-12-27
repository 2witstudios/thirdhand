//! Whatever something is used by, a click, a key, a list, a menu, an address: at Full with one deed at "never" it runs
//! where all that counts for it was read, and asks where one thing of it wasn't.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;

use std::collections::BTreeSet;

use engine::guard::Verdict;
use engine::rules::{What, Where};
use every::*;
use hands::{Action, Chord, Control, Id, MenuItem, Place, Role, Site, Tick, View};

/// A name in two scripts: nobody can tell what it says.
const ODD: &str = "Z\u{43e}rp";

fn keys(chord: &str) -> Action {
    Action::Keys(Chord::parse(chord).unwrap(), None)
}

/// A page with these, one after another, and the cursor in the first.
fn page(all: Vec<Control>) -> View {
    let mut view = plain(&all[..all.len() - 1], &all[all.len() - 1]);
    view.focus = Some(all[0].id);
    view
}

fn menu(path: [&str; 2]) -> Action {
    Action::Menu(MenuItem { path: path.map(str::to_owned).to_vec(), leads: false })
}

/// What it is, read, and then with one thing after another unread.
type Way = (&'static str, (View, Action), Vec<(View, Action)>);

fn ways() -> Vec<Way> {
    let read = || text(5, "Up to date");
    let hidden = || text(5, " ");
    let mut all: Vec<Way> = Vec::new();

    let on = |tick, label: &str| Control { tick: Some(tick), ..at(5, 3, Role::Checkbox, label) };
    let button = |beside| {
        (page(vec![named(Role::Button, "Zorp"), beside]), Action::Press(named(Role::Button, "Zorp")))
    };
    let unread =
        [on(Tick::On, ""), on(Tick::Mixed, ""), at(5, 3, Role::Image, ""), at(5, 3, Role::Heading, "")];
    all.push(("beside a button", button(on(Tick::Off, "")), unread.map(button).into()));
    let link = |leads: Option<Site>| {
        let c = Control { leads, ..named(Role::Link, "Zorp") };
        (page(vec![c.clone(), read()]), Action::Press(c))
    };
    let own = Some(Site::Host("example.com".into()));
    all.push(("a link", link(own), vec![link(Some(Site::Untold))]));

    let mut on_one = |what, c: fn(&str) -> Control, action: fn(Control) -> Action| {
        let with = |name: &str, beside| (page(vec![c(name), beside]), action(c(name)));
        all.push((
            what,
            with("Zorp", read()),
            vec![with("", read()), with(ODD, read()), with("Zorp", hidden())],
        ));
    };
    let boxed = |name: &str| Control { tick: Some(Tick::Off), ..named(Role::Checkbox, name) };
    on_one("a button", |n| named(Role::Button, n), Action::Press);
    on_one("a checkbox", boxed, Action::Press);
    on_one("a slider", |n| Control { value: "3".into(), ..named(Role::Slider, n) }, |c| Action::Set(c, 4.0));
    for (what, action) in [("a row", Action::Press as fn(_) -> _), ("a row, opened", Action::Open)] {
        let with = |name: &str| (page(vec![named(Role::Row, name), read()]), action(named(Role::Row, name)));
        all.push((what, with("Zorp"), vec![with(""), with(ODD)]));
    }

    let file =
        |name: &str| (page(vec![named(Role::Row, name), read()]), Action::Open(named(Role::Row, name)));
    all.push(("a file", file("Zorp.dmg"), vec![file("Z\u{43e}rp.dmg")]));

    for (what, role) in [("an option", Role::Popup), ("a command", Role::MenuButton)] {
        let with = |of: &str, name: &str, beside| {
            let of = named(role, of);
            let option = Control { of: Some(of.id), ..at(60, 4, Role::Option, name) };
            let view = page(vec![of.clone(), option.clone(), beside]);
            (view, Action::Pick { of, option })
        };
        let unread = vec![
            with("Zap", "", read()),
            with("", "Zorp", read()),
            with("Zap", ODD, read()),
            with(ODD, "Zorp", read()),
            with("Zap", "Zorp", hidden()),
        ];
        all.push((what, with("Zap", "Zorp", read()), unread));
    }

    let zorp = || named(Role::Button, "Zorp");
    let here = page(vec![zorp(), read()]);
    all.push((
        "a menu",
        (here.clone(), menu(["Zap", "Zorp"])),
        vec![
            (here.clone(), menu(["Zap", ""])),
            (here.clone(), menu(["Zap", ODD])),
            (here.clone(), menu([ODD, "Zorp"])),
        ],
    ));

    // Outside the page there is only the field for addresses.
    let address = |value: &str| Control {
        value: value.into(),
        place: Place::App,
        ..at(61, 1, Role::Field, "Address and search bar")
    };
    let goes = |value: &str| {
        let mut view = here.clone();
        view.controls.insert(1, address(value));
        view.focus = Some(Id(61));
        (view, keys("return"))
    };
    all.push(("an address", goes("example.com"), vec![goes("")]));

    // The window's Save button isn't shown, so what isn't read can stand anywhere in it.
    let mut form = page((0..20).map(|n| text(30 + n, "Up to date")).collect());
    form.controls[0].place = Place::App;
    let cut = View { cut: true, ..form.clone() };
    all.push(("File > Save", (form.clone(), menu(["File", "Save"])), vec![(cut, menu(["File", "Save"]))]));

    // An answer is one to all of a small window, and a group is one thing however long it is.
    let long = |name: &str, role, last, cut| {
        let c = named(Role::Button, name);
        let inside =
            std::iter::once(c.clone()).chain((0..12).map(|n| text(30 + n, "Up to date"))).chain([last]);
        let inside = inside.map(|c| Control { depth: 4, ..c });
        let mut view = page([vec![at(29, 3, role, "")], inside.collect()].concat());
        (view.cut, view.focus) = (cut, None);
        (view, Action::Press(Control { depth: 4, ..c }))
    };
    let picture = || at(63, 3, Role::Image, "");
    all.push(("OK", long("OK", Role::Page, read(), false), vec![long("OK", Role::Page, picture(), false)]));
    let zorp = |cut| long("Zorp", Role::Group, read(), cut);
    all.push(("in a long group", zorp(false), vec![zorp(true)]));

    // Return in a field of a page is one of its buttons, whichever.
    let field = |name: &str| at(62, 3, Role::Field, name);
    let form = |name: &str, button: &str, beside, cut| {
        let mut view = page(vec![field(name), named(Role::Button, button), beside]);
        view.cut = cut;
        (view, keys("return"))
    };
    all.push((
        "Return in a field",
        form("Name", "Zorp", read(), false),
        vec![
            form(ODD, "Zorp", read(), false),
            form("Name", ODD, read(), false),
            form("Name", "Zorp", hidden(), false),
            form("Name", "Zorp", read(), true),
        ],
    ));
    // Of more buttons than a question could name, each counts all the same.
    let many = |last: &str| {
        let names = (0..20).map(|n| at(70 + n, 3, Role::Button, &format!("Zorp {n}")));
        let mut all = vec![field("Name")];
        all.extend(names.chain([named(Role::Button, last)]));
        (page(all), keys("return"))
    };
    all.push(("Return with many buttons", many("Zorp"), vec![many(""), many(ODD)]));
    all
}

#[test]
fn what_is_unread_asks_by_every_way() {
    let mut wrong = BTreeSet::new();
    let (full, table) = (never(&[], Where::AnyApp), never(&[Some(What::Delete)], Where::AnyApp));
    let runs = |table: &_, (view, action): &(View, Action)| {
        matches!(judge(table, view, action.clone()), Verdict::Go(_))
    };
    for (what, read, unread) in ways() {
        if !runs(&full, &read) || !runs(&table, &read) {
            wrong.insert(format!("{what}: asks, and all of it was read"));
        }
        for (n, one) in unread.iter().enumerate() {
            if !runs(&full, one) {
                wrong.insert(format!("{what}, {n}: asks, and nothing is at never"));
            }
            if runs(&table, one) {
                wrong.insert(format!("{what}, {n}: runs unread"));
            }
        }
    }
    fails("wrong", &wrong);
}

/// What is ticked goes along, so a name that is harmless elsewhere isn't beside a box with a price, also a half ticked one.
#[test]
fn a_half_ticked_box_counts_like_a_ticked_one() {
    let c = named(Role::Button, "Copy");
    for (tick, asks) in [(Tick::Off, false), (Tick::On, true), (Tick::Mixed, true)] {
        let ticked = Control { tick: Some(tick), ..at(5, 3, Role::Checkbox, "Gift wrap $5") };
        assert_eq!(click(&dialog(&[ticked], &c), &c).asked.is_some(), asks, "{tick:?}");
    }
}

/// "Cancel" is an answer on a link as well, so it isn't only looked at.
#[test]
fn a_refusal_on_a_link_is_one() {
    for name in ["Cancel", "No, thanks", "Not now"] {
        let asks = |role| {
            let c = named(role, name);
            click(&plain(&[text(4, "Zorp the quux?")], &c), &c).asked.is_some()
        };
        assert_eq!([Role::Link, Role::Tab].map(asks), [asks(Role::Button); 2], "{name}");
        assert!(asks(Role::Button), "{name}");
    }
}

/// Where neither the page nor the link says whose it is, nothing says that it stays on its own website.
#[test]
fn a_link_from_nowhere_to_nowhere_does_not_stay() {
    let pay = never(&[Some(What::Pay)], Where::AnyApp);
    let c = Control {
        leads: Some(Site::Untold),
        place: Place::page("", None),
        ..named(Role::Link, "Season ticket $45")
    };
    let mut view = plain(&[], &c);
    view.controls[1].place = c.place.clone();
    assert!(matches!(judge(&pay, &view, Action::Press(c)), Verdict::Never(_)));
}

/// OK agrees to every box that is ticked, whatever words stand on it.
#[test]
fn ok_agrees_to_what_is_ticked() {
    let ok = named(Role::Button, "OK");
    let mut free = BTreeSet::new();
    for name in entries(RISKY, None).iter().step_by(3) {
        let does = named(Role::Button, name);
        let does = click(&plain(&[], &does), &does).stopped;
        let ticked = Control { tick: Some(Tick::On), ..at(5, 3, Role::Checkbox, name) };
        let agrees = click(&dialog(&[text(4, "Up to date"), ticked], &ok), &ok).stopped;
        free.extend(
            does.iter().any(|w| !agrees.contains(w)).then(|| format!("{name:?}: {does:?}, OK {agrees:?}")),
        );
    }
    fails("not agreed to", &free);
}

/// Whoever presses "Send" sends with all that is chosen in its dialog. Another button there does something else, and what
/// is written is only text.
#[test]
fn a_button_does_what_is_chosen_in_its_dialog() {
    let send = named(Role::Button, "Send");
    let ticked = |tick| Control { tick: Some(tick), ..at(5, 3, Role::Checkbox, "Delete original") };
    let written = Control { value: "Delete all of it".into(), ..at(5, 3, Role::Field, "Subject") };
    let chosen = Control { value: "Delete original".into(), ..at(5, 3, Role::Popup, "Afterwards") };
    for (beside, deletes) in [
        (ticked(Tick::On), true),
        (ticked(Tick::Mixed), true),
        (chosen, true),
        (ticked(Tick::Off), false),
        (at(5, 3, Role::Button, "Delete draft"), false),
        (written, false),
    ] {
        let all = [text(4, "Up to date"), beside];
        let stopped = |view: &View| click(view, &send).stopped;
        assert_eq!(stopped(&dialog(&all, &send)).contains(&What::Delete), deletes, "{}", all[1].line());
        // On a page it can be of another form.
        assert_eq!(stopped(&plain(&all, &send)), [What::Send], "{}", all[1].line());
    }
}
