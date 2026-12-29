//! "Public" is chosen in a form and a file given to it: the file is asked about as ever, and Save names both.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::form::{PAGE, Step, does, on, page, save};
use common::{Desk, SITE};
use engine::guard::Question;
use engine::risk::Risk;
use hands::fake::{Does, Opens, Widget, w};
use hands::{Id, Place, Role};
use std::sync::atomic::Ordering;

const TAXES: &str = "C:\\made-up\\papers\\taxes 2026.pdf";

/// A form whose window for files is open. Once the file is given, that window is gone and the form shows the file's name.
fn form() -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let form =
        [on(w(Role::Radio, "Private")), w(Role::Radio, "Public"), w(Role::Button, "Photo: none"), save()];
    let goes = (7..11).map(|id| Does::Show(id, false));
    let opened = goes.chain([Does::Rename(5, "Photo: taxes 2026.pdf".into())]).collect();
    let desk = page(form.map(|w| deep(w, 1)).into());
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.nth(2).unwrap().control.depth = 1;
    let window = [
        deep(w(Role::Dialog, "Open"), 1),
        deep(w(Role::Combo, "File name:"), 2).holds(TAXES),
        deep(w(Role::Button, "Open"), 2).does(opened),
        deep(w(Role::Button, "Cancel"), 2),
    ];
    for (n, mut widget) in (7..).zip(window) {
        widget.control.id = Id(1000 + n);
        app.widgets.push(widget);
    }
    let disk = vec![(TAXES.to_owned(), TAXES.to_owned())];
    app.opens = Some(Opens { by: (8, 9), disk, page: Some(Place::page(PAGE, None)), ..Opens::default() });
    drop(world);
    desk
}

fn asked(desk: &Desk, steps: &[Step]) -> Vec<Question> {
    desk.person.asked.lock().unwrap().clear();
    does(desk, steps);
    desk.person.asked.lock().unwrap().clone()
}

#[test]
fn the_file_is_asked_about_as_ever_and_save_names_both() {
    let alone = asked(&form(), &[("click", "Open", "")]);
    // In one call and in one each.
    for together in [true, false] {
        let desk = form();
        desk.person.yes.store(true, Ordering::SeqCst);
        let steps = [("click", "Public", ""), ("click", "Open", ""), ("click", "Save", "")];
        let all: Vec<_> = if together {
            asked(&desk, &steps)
        } else {
            steps.iter().flat_map(|step| asked(&desk, &[*step])).collect()
        };
        let [_, open, save] = &all[..] else { panic!("{all:?}") };
        assert_eq!((&open.what, open.risk, &open.always), (&alone[0].what, alone[0].risk, &alone[0].always));
        assert!(open.what.contains(TAXES) && open.what.contains(&format!("on {SITE}")), "{}", open.what);
        assert_eq!(save.risk, Risk::Publish, "{save:?}");
        assert!(save.what.contains("“Public”") && save.what.contains("taxes 2026.pdf"), "{}", save.what);
        assert_eq!(desk.record(), ["saved"]);
    }
}

/// Whatever the file is called, "Public" is told: as many names as there can be don't take its room.
#[test]
fn a_long_name_takes_nothing_from_public() {
    for length in [20, 60, 120, 250] {
        let desk = form();
        desk.person.yes.store(true, Ordering::SeqCst);
        let name = format!("{} taxes.pdf", "long name ".repeat(length / 10).trim());
        asked(&desk, &[("click", "Public", ""), ("click", "Open", "")]);
        desk.fake.world().apps[0].nth(5).unwrap().control.label = format!("Photo: {name}");
        let all = asked(&desk, &[("click", "Save", "")]);
        let [save] = &all[..] else { panic!("{all:?}") };
        assert_eq!(save.risk, Risk::Publish);
        assert!(save.what.contains("“Public”") && save.what.contains("long name"), "{length}: {}", save.what);
    }
}

/// The same in a dialog of the page that has a button to refuse. What is chosen there waits for "Save".
fn dialog() -> Desk {
    let desk = form();
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    (3..7).for_each(|id| app.nth(id).unwrap().control.depth = 2);
    app.nth(4).unwrap().control.label = "Store release".into();
    for (at, id, depth, mut widget) in
        [(6, 12, 2, w(Role::Button, "Cancel")), (2, 11, 1, w(Role::Dialog, "New"))]
    {
        (widget.control.id, widget.control.depth) = (Id(1000 + id), depth);
        app.widgets.insert(at, widget.at(PAGE));
    }
    drop(world);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// A page can publish as soon as it has the file, so the question for that is the one that has it all.
#[test]
fn a_file_asks_about_what_nobody_was_asked_about() {
    let (release, open) = (("click", "Store release", ""), ("click", "Open", ""));
    let always = asked(&dialog(), &[open])[0].always.clone().expect("one for its folder");
    let mut desk = dialog();
    desk.caller.kept.push(always);
    assert_eq!(asked(&desk, &[open]).len(), 0, "the folder is allowed");
    let reopened = || (7..11).for_each(|id| desk.fake.world().apps[0].nth(id).unwrap().hidden = false);
    reopened();
    let warns = "Everything here is published for everyone to see.";
    let mut world = desk.fake.world();
    let mut text = w(Role::Text, "").holds(warns).at(PAGE);
    text.control.id = Id(1013);
    world.apps[0].widgets.insert(2, text);
    drop(world);
    assert_eq!(asked(&desk, &[release]).len(), 0);
    let all = asked(&desk, &[open]);
    let [both] = &all[..] else { panic!("{all:?}") };
    for says in [TAXES, SITE, warns, "“Store release” on, which may make something public"] {
        assert!(both.what.contains(says), "{}", both.what);
    }
    assert!(both.always.is_none() && both.for_job.is_none(), "{both:?}");
    // From then on it is as if it had been asked about where it was chosen.
    reopened();
    assert_eq!(asked(&desk, &[open]).len(), 0);
    let all = asked(&desk, &[("click", "Save", "")]);
    assert!(all.len() == 1 && all[0].what.contains("“Store release”"), "{all:?}");
}

/// A sum in the path of the file is none, with a choice as without.
#[test]
fn a_sum_in_its_path_costs_nothing() {
    let desk = dialog();
    let bill = "C:\\made-up\\papers\\bill $500.pdf".to_owned();
    let mut world = desk.fake.world();
    world.apps[0].nth(8).unwrap().control.value.clone_from(&bill);
    world.apps[0].opens.as_mut().unwrap().disk = vec![(bill.clone(), bill)];
    drop(world);
    let all = asked(&desk, &[("click", "Store release", ""), ("click", "Open", "")]);
    let [both] = &all[..] else { panic!("{all:?}") };
    assert!(both.what.contains("bill $500.pdf") && both.what.contains("“Store release”"), "{both:?}");
    assert_eq!(both.each_time, Some("it does more than one thing"));
}

/// Nor is it known whose window it is: then it can be for any page.
#[test]
fn also_if_no_page_is_known_to_have_asked() {
    let desk = dialog();
    desk.fake.world().apps[0].opens.as_mut().unwrap().page = None;
    let all = asked(&desk, &[("click", "Store release", ""), ("click", "Open", "")]);
    // First whether it may be on a page that nobody knows.
    let [_, both] = &all[..] else { panic!("{all:?}") };
    assert!(both.what.contains(TAXES) && both.what.contains("“Store release” on, which"), "{both:?}");
    // Nor which file.
    let desk = dialog();
    let mut world = desk.fake.world();
    world.apps[0].opens.as_mut().unwrap().page = None;
    world.apps[0].nth(8).unwrap().control.value = "notes.txt".into();
    drop(world);
    let all = asked(&desk, &[("click", "Store release", ""), ("click", "Open", "")]);
    let told =
        |q: &Question| q.what.contains("can't be told") && q.what.contains("“Store release” on, which");
    assert!(all.iter().any(told), "{all:?}");
}

/// The window can be for a page behind the one with the cursor, and a key that nobody can tell goes to it.
#[test]
fn also_by_a_key_while_the_cursor_is_on_another_page() {
    let desk = dialog();
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.opens.as_mut().unwrap().page = None;
    let mut field = w(Role::Field, "Search").at("https://other.example.com/");
    field.control.id = Id(1014);
    app.widgets.push(field);
    drop(world);
    asked(&desk, &[("click", "Store release", "")]);
    desk.fake.world().apps[0].focus = Some(Id(1014));
    let all = asked(&desk, &[("press", "alt+o", "")]);
    let told = |q: &Question| {
        q.what.contains("can give a file (it can't be told which) to the website")
            && q.what.contains("until now: “Store release” on, which")
    };
    assert!(all.iter().any(told), "{all:?}");
}
