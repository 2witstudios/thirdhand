//! How long judging takes in a large window: a page of 2,000 controls. It prints the times,
//! which hang on the computer and on what else it does; `docs/guard.md` has some. What fails is far beyond them.
// What it takes is real time, which the fake's clock doesn't tell.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

mod common;

use std::time::{Duration, Instant};

use engine::guard::{Case, Guard};
use engine::rules::Caller;
use hands::{Action, App, Control, Id, Kind, Moment, Place, Role, View};

const WORDS: [(Role, &str); 6] = [
    (Role::Text, "The quarterly figures were sent to the board on Monday, and nobody has answered yet."),
    (Role::Link, "Read more about it"),
    (Role::Button, "Add to list"),
    (Role::Row, "Ana Silva, invoice 1043, $134.00, due in 30 days"),
    (Role::Checkbox, "Keep me posted"),
    (Role::Field, "Notes"),
];

fn page(many: u64) -> View {
    let control = |(id, (role, words)): (u64, &(Role, &str))| {
        let text = format!("{words} {id}");
        let (label, value) = if *role == Role::Text { (String::new(), text) } else { (text, String::new()) };
        Control {
            id: Id(id),
            role: *role,
            place: Place::page("https://example.com/", None),
            label,
            value,
            ..Control::default()
        }
    };
    View { controls: (1..=many).zip(WORDS.iter().cycle()).map(control).collect(), ..View::default() }
}

/// The best of a few, which other work on the computer disturbs least.
fn takes(view: &View, role: Role) -> Duration {
    let app = App {
        run: 1,
        name: "App".into(),
        kind: Kind::Browser,
        running: true,
        installed: true,
        key: String::new(),
    };
    let c = view.controls.iter().find(|c| c.role == role).unwrap();
    let once = |_| {
        let case = Case {
            app: app.clone(),
            action: Action::Press(c.clone()),
            view,
            gone: &[],
            marked: false,
            stood: false,
            now: Moment::default(),
        };
        let at = Instant::now();
        drop(Guard::default().judge(&common::table(&Caller::default()), case, None));
        at.elapsed()
    };
    (0..4).map(once).min().unwrap()
}

#[test]
fn a_window_of_two_thousand_controls() {
    let (small, large) = (page(200), page(2_000));
    for role in [Role::Button, Role::Link, Role::Checkbox] {
        let (few, many) = (takes(&small, role), takes(&large, role));
        println!("{role:?}: {few:?} among 200 controls, {many:?} among 2,000");
        assert!(many < Duration::from_secs(5), "{role:?}: {many:?}");
    }
}
