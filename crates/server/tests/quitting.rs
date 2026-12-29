//! Quitting in the middle of what agents do: the step that is under way ends first, and nothing of theirs is left behind.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::BufReader;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Desk, LONG, has, read};
use hands::fake::apps;
use serde_json::json;
use server::Served;
use server::link::{self, Want};

/// The person's own app.
const THEIRS: Option<u64> = Some(99);

fn until(what: &str, is: impl Fn() -> bool) {
    let end = Instant::now() + LONG;
    while !is() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Quits, and says how long that took.
fn quits(desk: &Desk) -> Duration {
    let (from, mut to, end) = desk.connect(None);
    let began = Instant::now();
    let said = link::ask(Want::Quit, &mut BufReader::new(from), &mut to);
    assert_eq!((said, end.recv_timeout(LONG)), (Ok("ended".into()), Ok(Served::Quit)));
    began.elapsed()
}

/// A form whose button works only in front, and whose app takes this long for each step.
fn slow(ms: u64) -> Desk {
    let mut form = apps::form(1);
    form.widgets.iter_mut().filter(|w| w.control.label == "Import…").for_each(|w| w.shy = true);
    let desk = Desk::new(vec![form]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.pace.slow.store(ms, Ordering::SeqCst);
    desk
}

/// The platform ends the process as soon as `serve` says so, whatever still runs in it. So from then on the front is the
/// person's, whenever they quit, and nothing more is done. A press that has begun is done to its end.
#[test]
fn the_front_is_back_before_it_ends() {
    let quits_after = |ms: u64| {
        let desk = slow(40);
        let mut c = desk.client();
        let waits = json!({"do": "wait", "target": "never there", "seconds": 9});
        let id = c.post_act("Form", json!([{"do": "click", "target": "Import…"}, waits]));
        until("a step has begun", || desk.person.pace.begun.load(Ordering::SeqCst) > 0);
        std::thread::sleep(Duration::from_millis(ms));
        let lent = desk.fake.world().front != THEIRS;
        let took = quits(&desk);
        let front = desk.fake.world().front;
        let record = desk.record();
        assert_eq!(front, THEIRS, "after {ms} ms");
        assert!(took < Duration::from_secs(2), "the rest of the call isn't waited for: {took:?}");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!((desk.record(), desk.fake.world().front), (record.clone(), front), "after {ms} ms");
        has(&read(&c.answer(id)).1, "Cancelled.");
        (lent, !record.is_empty())
    };
    let seen: Vec<(bool, bool)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..32).map(|n| s.spawn(move || quits_after(n * 25))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    // In some of them it was lent just then, and the press was still done in one of those and not begun in another.
    assert!(seen.contains(&(true, true)) && seen.contains(&(true, false)), "{seen:?}");
}

#[test]
fn nothing_new_begins_once_it_ends() {
    let desk = slow(1000);
    let (mut one, mut two) = (desk.client(), desk.client());
    let id = one.post_act("Form", json!([{"do": "click", "target": "Newsletter"}]));
    until("a step has begun", || desk.person.pace.begun.load(Ordering::SeqCst) > 0);
    std::thread::scope(|s| {
        s.spawn(|| quits(&desk));
        std::thread::sleep(Duration::from_millis(100));
        let (ok, text) = two.look("Form");
        assert!(!ok);
        has(&text, "updated or ended, so nothing was done");
    });
    one.answer(id);
}

/// The person stopped the agents, and their yes to "let agents go on" comes just as it ends. That is too late: they stay
/// stopped, also after its next start.
#[test]
fn a_yes_as_it_ends_lets_nobody_go_on() {
    let desk = slow(0);
    desk.host.stop();
    desk.person.away.store(true, Ordering::SeqCst);
    let (from, mut to, _) = desk.connect(None);
    let says = std::thread::spawn(move || link::ask(Want::Resume, &mut BufReader::new(from), &mut to));
    until("it was asked", || !desk.person.confirms.lock().unwrap().is_empty());
    let took = quits(&desk);
    assert!(took < Duration::from_secs(1), "{took:?}");
    let said = says.join().unwrap();
    assert!(said.is_err() && desk.host.is_stopped(), "{said:?}");
    assert!(Desk::host(&desk.fake, &desk.person, &desk.note).is_stopped());
}

/// A question that nobody answers closes.
#[test]
fn an_open_question_is_not_waited_for() {
    let desk = slow(0);
    desk.person.away.store(true, Ordering::SeqCst);
    let mut c = desk.client();
    let id = c.post_act("Form", json!([{"do": "click", "target": "Import…"}]));
    until("it was asked", || !desk.person.asked.lock().unwrap().is_empty());
    let took = quits(&desk);
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert!(!read(&c.answer(id)).0 && desk.record().is_empty());
}

/// An app that hangs can't keep it from ending.
#[test]
fn it_ends_after_three_seconds_all_the_same() {
    let desk = slow(5000);
    let mut c = desk.client();
    c.post_act("Form", json!([{"do": "click", "target": "Newsletter"}]));
    until("a step has begun", || desk.person.pace.begun.load(Ordering::SeqCst) > 0);
    let took = quits(&desk);
    assert!((3000..4500).contains(&took.as_millis()), "{took:?}");
}

/// Quitting stops nobody: only a stop of the person's is there after the next start, however often it is asked to end.
#[test]
fn quitting_alone_leaves_no_stop_behind() {
    let after = |before: &dyn Fn(&Desk)| {
        let desk = slow(0);
        before(&desk);
        for _ in 0..3 {
            quits(&desk);
        }
        (desk.note.exists(), Desk::host(&desk.fake, &desk.person, &desk.note).is_stopped())
    };
    assert_eq!(after(&|_| ()), (false, false));
    let goes_on = |desk: &Desk| {
        desk.host.stop();
        desk.host.go_on().unwrap();
    };
    assert_eq!(after(&goes_on), (false, false));
    assert_eq!(after(&|desk| assert!(desk.host.stop())), (true, true));
}
