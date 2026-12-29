use std::cell::RefCell;
use std::sync::Arc;

use engine::{Engine, Limits};
use hands::fake::Fake;

use super::*;

/// Nobody is asked in these tests but by `put`.
struct Nobody;

impl server::Window for Nobody {
    fn ask(&self, _: &engine::guard::Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
        engine::guard::Said::No
    }
    fn confirm(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> bool {
        false
    }
}

fn host(name: &str) -> Host {
    let note = std::env::temp_dir().join(format!("thirdhand-settings-{}-{name}", std::process::id()));
    let engine = Engine::new(Arc::new(Fake::new(Vec::new())), Limits::default());
    Host::new(engine, Box::new(Nobody), Box::new(server::Strangers), note.join("stopped"))
}

/// Presses these buttons one after the other, and gives all that was shown.
fn press(host: &Host, names: &[&str]) -> Vec<String> {
    let (left, shown) = (RefCell::new(names.iter()), RefCell::new(Vec::new()));
    let put = |heading: &str, words: &str, buttons: &[Button<'_>]| {
        shown.borrow_mut().push(format!("{heading}\n{words}"));
        let next = left.borrow_mut().next().copied().unwrap_or("Close");
        let found = buttons.iter().find(|(name, _)| *name == next);
        found.unwrap_or_else(|| panic!("no {next} in {buttons:?}")).1
    };
    while turn(host, &put) {}
    shown.into_inner()
}

#[test]
fn never_ask_me_is_turned_on_after_its_price_and_off_at_once() {
    let host = host("never");
    let shown = press(&host, &["Never ask me", "Don’t"]);
    assert!(shown[1].contains("every program on this PC") && !host.never_asks());
    let shown = press(&host, &["Never ask me", "Never ask me"]);
    assert!(host.never_asks() && shown[2].contains("“Never ask me” is on"), "{shown:?}");
    press(&host, &["Ask me again"]);
    assert!(!host.never_asks());
}

#[test]
fn the_stop_is_there_and_turns_it_off() {
    let host = host("stop");
    let shown =
        press(&host, &["Never ask me", "Never ask me", "Stop agents", "Never ask me", "Never ask me", "OK"]);
    assert!(host.is_stopped() && !host.never_asks(), "{shown:?}");
    assert!(
        shown[3].contains("Agents are stopped.") && shown[5].contains("Let them go on first."),
        "{shown:?}"
    );
    press(&host, &["Let agents go on"]);
    assert!(!host.is_stopped() && !host.never_asks());
}

#[test]
fn connecting_begins_here_and_says_what_comes_next() {
    let shown = press(&host("connect"), &["Connect a phone", "OK"]);
    assert!(shown[0].contains("until thirdhand ends: 0") && shown[1].contains("on your phone now"));
}

#[test]
fn how_long_ago_is_said_in_a_word() {
    let said = |hours: u64| since(Duration::from_secs(hours * 3600));
    assert_eq!([said(0), said(1), said(50)], ["within the last hour", "1 h ago", "2 days ago"]);
}
