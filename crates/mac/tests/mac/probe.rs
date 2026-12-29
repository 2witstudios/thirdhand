//! Measuring only: each part of the row for lists on its own, so that one that fails doesn't hide the next.
#![allow(clippy::all)]
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use hands::{Action, App, Chord, Control, View};
use mac_hands::{Mac, front};

use super::{act, lines, until};

pub(super) fn page() -> String {
    String::new()
}

fn find(v: &View, name: &str) -> Option<Control> {
    v.controls.iter().find(|c| c.label == name).cloned()
}

/// What came of it, what the page heard last, and whether the browser has the front.
fn tried(mac: &Mac, app: &App, what: &str, v: &View, action: Action) {
    let done = catch_unwind(AssertUnwindSafe(|| format!("{:?}", act(mac, app, v, action))));
    std::thread::park_timeout(Duration::from_millis(500));
    let v = until(mac, app, "the page", |_| true);
    let heard = lines(&v).iter().find_map(|l| Some(l.split_once("Heard ")?.1.to_owned()));
    let at = v.focus.and_then(|f| v.controls.iter().find(|c| c.id == f)).map(Control::line);
    println!(
        "       PROBE {what} | {} | heard {heard:?} | cursor told at {at:?} | in front {}",
        done.unwrap_or_else(|_| "no leave".into()),
        front::now().app == Some(app.run)
    );
}

pub(super) fn tries(browser: &str, mac: &Mac, app: &App, open: &dyn Fn(&str)) {
    open("lists");
    let read = || until(mac, app, "the page of lists", |v| !v.loading && find(v, "Page pick").is_some());
    read();
    std::thread::park_timeout(Duration::from_secs(1));
    for name in ["Page combo", "Page select", "Page chooser", "Page pick", "Typed input"] {
        for (place, first) in [("elsewhere", "Page listbox"), ("on it", name)] {
            let v = read();
            tried(
                mac,
                app,
                &format!("{browser} | cursor to {first}"),
                &v,
                Action::Focus(find(&v, first).unwrap()),
            );
            for (way, action) in [
                ("Press", Action::Press as fn(Control) -> Action),
                ("Unfold", Action::Unfold as fn(Control) -> Action),
            ] {
                let v = read();
                let c = find(&v, name).unwrap();
                tried(mac, app, &format!("{browser} | {way} {name}, cursor {place}"), &v, action(c));
            }
        }
    }
    let menus = [("Page keys", "First"), ("Page bare", "Fourth"), ("Page around", "Third")];
    for (on, inner) in menus.into_iter().chain([("Own plain", "Own plain"), ("Own link", "Own link")]) {
        for key in ["down", "up", "f4", "alt+down", "end"] {
            for at in if on == inner { vec![on] } else { vec![on, inner] } {
                let v = read();
                tried(
                    mac,
                    app,
                    &format!("{browser} | cursor to {on}"),
                    &v,
                    Action::Focus(find(&v, on).unwrap()),
                );
                let v = read();
                let Some(c) = find(&v, at) else {
                    println!("       PROBE {browser} | no {at}");
                    continue;
                };
                let keys = Action::Keys(Chord::parse(key).unwrap(), Some(c));
                tried(mac, app, &format!("{browser} | {key} on {on}, judged for {at}"), &v, keys);
            }
        }
    }
}
