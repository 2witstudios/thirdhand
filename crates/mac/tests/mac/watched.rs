//! Whether a list came up and went, by what its app tells and by a look at the screen.

use std::time::Duration;

use engine::{Engine, Outcome};
use mac_hands::clock;
use objc2_core_graphics::CGWindowLevelKey;
use serde_json::json;

use super::call;
use super::form::{self, Form};

/// Whether a list came up once and went, as its app tells it. The test's own clock can miss one that is there for a moment only: once on
/// macOS 26 (run 52367089817). What it does see has to be one that came and went.
pub(super) fn once(told: &[String], changes: &[Duration]) -> bool {
    let menu: Vec<_> = told
        .iter()
        .filter_map(|t| t.split(',').next().filter(|t| *t == "menu begins" || *t == "menu ends"))
        .collect();
    menu == ["menu begins", "menu ends"] && matches!(changes.len(), 0 | 2)
}

/// Whether it was there for a short time only. One that the test's own clock missed was gone between two of its looks.
pub(super) fn briefly(changes: &[Duration]) -> bool {
    match changes {
        [] => true,
        [came, went] => *went - *came < Duration::from_millis(300),
        _ => false,
    }
}

/// One that never came up, didn't go or came twice is told, whatever the test's own clock saw.
pub(super) fn rows() {
    let (begins, ends, ms) =
        ("menu begins, app active: false", "menu ends, app active: false", Duration::from_millis);
    for (told, changes, is) in [
        (&["menu asked Quick", begins, ends, "Quick=Business"][..], &[ms(20), ms(60)][..], true),
        (&[begins, ends], &[], true),
        (&["menu asked Quick"], &[], false),
        (&["Quick=Business"], &[ms(20), ms(60)], false),
        (&[begins], &[], false),
        (&[begins, ends], &[ms(20)], false),
        (&[begins, ends, begins, ends], &[ms(20), ms(60)], false),
        (&[begins, ends], &[ms(20), ms(60), ms(90), ms(120)], false),
    ] {
        let told: Vec<_> = told.iter().map(|t| (*t).to_owned()).collect();
        assert_eq!(once(&told, changes), is, "{told:?}, {changes:?}");
    }
}

/// Chooses in this list, and says how the step ended and when the list came up and went, by a clock of the test's own.
pub(super) fn choose_and_watch(engine: &Engine, form: &Form, name: &str) -> (Outcome, Vec<Duration>) {
    let (run, from) = (form.run, clock::now());
    let watch = std::thread::spawn(move || {
        let (mut changes, mut last, mut gap) = (Vec::<Duration>::new(), from, Duration::ZERO);
        while clock::now().since(from) < Duration::from_secs(4) {
            let now = clock::now();
            (last, gap) = (now, gap.max(now.since(last)));
            let menus = form::on_level(CGWindowLevelKey::PopUpMenuWindowLevelKey);
            if menus.iter().any(|w| w.1 == run) == changes.len().is_multiple_of(2) {
                changes.push(clock::now().since(from));
            }
            std::thread::park_timeout(Duration::from_millis(2));
        }
        (changes, gap)
    });
    let out = engine.act(&call(), "Contract", &json!([{"do": "choose", "target": name, "text": "Business"}]));
    println!("       {name}: over after {:?}, {:?}", clock::now().since(from), out.receipts);
    let (changes, gap) = watch.join().unwrap();
    let at: Vec<_> = changes.iter().map(|c| format!("{:.1}", c.as_secs_f64() * 1000.0)).collect();
    if at.is_empty() {
        println!(
            "       the test's own clock saw no list: it never came, or was missed. It looked every {gap:.0?} at least"
        );
    } else {
        println!("       its list came and went after {} ms", at.join(" and "));
    }
    (out, changes)
}
