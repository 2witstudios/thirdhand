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
