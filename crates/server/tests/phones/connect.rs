//! Connecting a phone: only after the person asked for it at the computer, and only the one whose code they see. The cipher is
//! made up.

use std::sync::atomic::Ordering::SeqCst;

use crate::cipher::{encoded, key, point};
use crate::common::mute::{pause, until};
use crate::common::{Client, Desk, has};
use crate::pc::{Here, bare, brings, comes, connects, pc};
use serde_json::{Value, json};

fn no(why: &str) -> Value {
    json!({"connected": false, "why": why})
}

/// The phones that can answer, as a client hears of them.
fn listed(c: &mut Client) -> Value {
    c.ask("dev.thirdhand/phones", json!({}))["result"]["keys"].take()
}

fn ids(of: &[u8]) -> Value {
    of.iter().map(|n| key(*n).id().to_owned()).collect()
}

fn none(desk: &Desk) {
    assert!(desk.host.phones().is_empty(), "{:?}", desk.host.phones());
}

#[test]
fn the_right_code_connects_it_until_it_is_taken_off() {
    let (desk, here) = bare(60_000);
    let mut c = desk.client();
    assert_eq!(listed(&mut c), json!([]));
    assert_eq!(connects(&desk, &here, 1), json!({"connected": true, "kept": false}));
    let picked = here.picked.lock().unwrap().clone();
    assert_eq!(picked.len(), 4);
    for (three, group) in picked.iter().zip(key(1).code()) {
        assert_eq!(three.iter().filter(|g| *g == group).count(), 1, "{three:?}");
    }
    connects(&desk, &here, 2);
    assert_eq!(listed(&mut c), ids(&[1, 2]));
    let phones = desk.host.phones();
    assert_eq!((&*phones[0].name, &phones[0].key), ("Phone 1", &key(1)));
    desk.host.take_off(key(1).id());
    assert_eq!(listed(&mut c), ids(&[2]));
    assert!(here.told.lock().unwrap().is_empty());
}

/// Whoever carries it can bring a key at any time. Only the person's press lets one in, and only one.
#[test]
fn without_the_persons_press_no_key_is_looked_at() {
    let (desk, here) = bare(60_000);
    let mut c = desk.client();
    here.phone.store(1, SeqCst);
    assert_eq!(brings(&mut c, 1), no("not-open"));
    assert_eq!(connects(&desk, &here, 1)["connected"], true);
    here.phone.store(2, SeqCst);
    assert_eq!(brings(&mut c, 2), no("not-open"));
    // It is over after its time too.
    let (desk, here) = bare(100);
    desk.host.connects().unwrap();
    pause(150);
    assert_eq!(brings(&mut desk.client(), 1), no("not-open"));
    assert!(here.picked.lock().unwrap().is_empty());
    none(&desk);
}

/// One wrong group is enough, wherever it is, and that is said only after the fourth.
#[test]
fn a_wrong_group_connects_nothing() {
    for wrong in 1..=4 {
        let (desk, here) = bare(60_000);
        here.wrong.store(wrong, SeqCst);
        assert_eq!(connects(&desk, &here, 1), no("refused"));
        assert_eq!(here.picked.lock().unwrap().len(), 4);
        let told = here.told.lock().unwrap().join(" ");
        has(&told, "This isn't your phone's code.");
        none(&desk);
        assert_eq!(brings(&mut desk.client(), 1), no("not-open"), "it takes another press");
    }
}

/// An exchanged key has another code, so the person finds none of theirs.
#[test]
fn a_key_that_was_exchanged_is_none_of_theirs() {
    let (desk, here) = bare(60_000);
    desk.host.connects().unwrap();
    here.phone.store(1, SeqCst);
    assert_eq!(brings(&mut desk.client(), 9), no("refused"));
    assert_eq!(here.picked.lock().unwrap().len(), 1, "that ends it at once");
    has(&here.told.lock().unwrap().join(" "), "Something on the way may have exchanged it.");
    none(&desk);
    // They hear nothing of a window that they never saw.
    let (desk, here) = bare(60_000);
    here.unseen.store(true, SeqCst);
    assert_eq!(connects(&desk, &here, 1), no("refused"));
    assert!(here.told.lock().unwrap().is_empty());
    none(&desk);
}

#[test]
fn a_message_that_is_wrong_uses_up_nothing() {
    let (desk, here) = bare(60_000);
    let mut c = desk.client();
    here.phone.store(1, SeqCst);
    desk.host.connects().unwrap();
    let with = |field: &str, to: Value| {
        let mut other = comes(1);
        other[field] = to;
        other
    };
    let mut off = point(1);
    off[1..].fill(0);
    for wrong in [
        json!({}),
        with("key", json!("AAAA")),
        with("key", json!(7)),
        // No point of the curve.
        with("key", json!(encoded(&off))),
        with("key", json!(encoded(&[5; 65]))),
        with("name", json!("")),
        with("name", json!("\u{202e}\n")),
        with("name", json!("x".repeat(41))),
        with("name", Value::Null),
    ] {
        let said = c.ask("dev.thirdhand/connect", wrong.clone());
        assert_eq!(
            (&said["result"]["connected"], &said["result"]["why"]),
            (&json!(false), &json!("wrong")),
            "{wrong}"
        );
    }
    assert!(here.picked.lock().unwrap().is_empty());
    assert_eq!(brings(&mut c, 1)["connected"], true);
}

#[test]
fn only_one_key_is_looked_at_and_a_lock_or_the_time_ends_that() {
    let (desk, here) = bare(60_000);
    here.idle.store(true, SeqCst);
    desk.host.connects().unwrap();
    let (mut first, mut second) = (desk.client(), desk.client());
    let sent = first.post("dev.thirdhand/connect", comes(1));
    until("it is looked at", || here.picked.lock().unwrap().len() == 1);
    // Also if the person pressed again.
    desk.host.connects().unwrap();
    assert_eq!(brings(&mut second, 2), no("busy"));
    here.locked.store(true, SeqCst);
    assert_eq!(first.answer(sent)["result"]["why"], "locked");
    // Nothing is begun behind the lock.
    assert_eq!(brings(&mut second, 2), no("locked"));
    assert_eq!(here.picked.lock().unwrap().len(), 1);
    none(&desk);

    let (desk, here) = bare(300);
    here.idle.store(true, SeqCst);
    assert_eq!(connects(&desk, &here, 1), no("time"));
    none(&desk);
}

/// A lock between two looks.
#[test]
fn a_lock_right_after_the_fourth_group_connects_nothing() {
    let (desk, here) = bare(60_000);
    here.locks.store(true, SeqCst);
    assert_eq!(connects(&desk, &here, 1), no("locked"));
    none(&desk);
}

#[test]
fn a_lock_that_is_over_again_still_connects_nothing() {
    let (desk, here) = bare(60_000);
    here.locked_once.store(true, SeqCst);
    assert_eq!(connects(&desk, &here, 1), no("locked"));
    none(&desk);
}

#[test]
fn whoever_brought_it_and_is_gone_connects_nothing() {
    let (desk, here) = bare(60_000);
    here.idle.store(true, SeqCst);
    desk.host.connects().unwrap();
    let mut c = desk.client();
    c.post("dev.thirdhand/connect", comes(1));
    until("it is looked at", || here.open.load(SeqCst) == 1);
    c.die();
    until("the window is closed", || here.open.load(SeqCst) == 0);
    none(&desk);
}

#[test]
fn sixteen_phones_are_the_most() {
    let (desk, here) = pc(60_000);
    for n in 3..=16 {
        assert_eq!(connects(&desk, &here, n)["connected"], true, "{n}");
    }
    has(desk.host.connects().unwrap_err(), "16 phones are connected. Take one off first.");
    desk.host.take_off(key(3).id());
    assert_eq!(connects(&desk, &here, 17)["connected"], true);
    assert_eq!(desk.host.phones().len(), 16);
}

/// A phone makes a new key each time, so one that is connected again would count twice.
#[test]
fn an_older_one_of_the_same_name_is_taken_off_if_they_say_so() {
    for yes in [true, false] {
        let (desk, here) = pc(60_000);
        desk.person.yes.store(yes, SeqCst);
        desk.person.away.store(false, SeqCst);
        desk.host.connects().unwrap();
        here.phone.store(3, SeqCst);
        let mut again = comes(3);
        again["name"] = json!("Phone 1");
        let mut c = desk.client();
        assert_eq!(c.ask("dev.thirdhand/connect", again)["result"]["connected"], true);
        assert_eq!(listed(&mut c), if yes { ids(&[2, 3]) } else { ids(&[1, 2, 3]) });
    }
}

/// Brings phone 3 under the name of the first, up to the question whether that one is to go.
fn again(desk: &Desk, here: &Here) -> (Client, u64) {
    desk.person.away.store(true, SeqCst);
    desk.host.connects().unwrap();
    here.phone.store(3, SeqCst);
    let mut again = comes(3);
    again["name"] = json!("Phone 1");
    let mut c = desk.client();
    let sent = c.post("dev.thirdhand/connect", again);
    until("they are asked", || !desk.person.confirms.lock().unwrap().is_empty());
    (c, sent)
}

#[test]
fn a_lock_during_the_question_about_the_older_phone_connects_nothing() {
    let (desk, here) = pc(60_000);
    let (mut c, sent) = again(&desk, &here);
    here.locked.store(true, SeqCst);
    // It is noticed, and over again before they answer.
    pause(1_300);
    here.locked.store(false, SeqCst);
    desk.person.away.store(false, SeqCst);
    assert_eq!(c.answer(sent)["result"]["why"], "locked");
    assert_eq!(listed(&mut c), ids(&[1, 2]));
}

#[test]
fn the_question_about_the_older_phone_ends_with_whoever_brought_the_new_one() {
    let (desk, here) = pc(60_000);
    let (mut c, _) = again(&desk, &here);
    c.die();
    // The next question gets its turn only once that one is gone.
    until("it is over", || desk.host.connects().is_ok() && brings(&mut desk.client(), 3) != no("busy"));
    assert_eq!(listed(&mut desk.client()), ids(&[1, 2, 3]));
}

/// Where no phone can answer, as on the Mac, there are no such methods.
#[test]
fn without_a_window_that_can_do_it_there_is_no_such_method() {
    let desk = Desk::new(vec![hands::fake::apps::form(1)]);
    let mut c = desk.client();
    for method in ["dev.thirdhand/connect", "dev.thirdhand/phones", "dev.thirdhand/other"] {
        assert_eq!(c.ask(method, comes(1))["error"]["code"], -32601, "{method}");
    }
}
