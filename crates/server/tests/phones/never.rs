//! "Never ask me", turned on by hand at the computer.

use std::io::BufReader;
use std::sync::atomic::Ordering::SeqCst;

use crate::common::asking::risky;
use crate::common::mute::{pause, until};
use crate::common::{Desk, has, read};
use crate::pc::{bare, connects, pc, reaches_phones};
use crate::{Asked, LOCKED, asks};
use serde_json::json;
use server::link;

/// How often anybody was asked about a step.
fn asked(desk: &Desk) -> usize {
    desk.person.asked.lock().unwrap().len()
}

#[test]
fn each_step_is_done_unasked_until_it_is_turned_off() {
    let (desk, here) = pc(300);
    desk.host.never_ask(true).unwrap();
    assert!(desk.host.never_asks());
    // Whether or not its client reaches phones.
    for mut c in [desk.client(), reaches_phones(&desk)] {
        let (ok, text) = c.act("Form", risky());
        assert!(ok, "{text}");
    }
    assert_eq!((desk.record().len(), asked(&desk)), (2, 0));
    let status = || {
        let (from, mut to, _) = desk.connect(None);
        link::ask(link::Want::Status, &mut BufReader::new(from), &mut to).unwrap()
    };
    assert_eq!(status(), "ready\nnever asks: the person turned that on");
    desk.host.never_ask(false).unwrap();
    assert_eq!(status(), "ready");
    assert!(!desk.client().act("Form", risky()).0);
    assert_eq!((desk.record().len(), asked(&desk)), (2, 1));
    assert!(here.picked.lock().unwrap().is_empty());
}

#[test]
fn a_never_among_the_rules_still_refuses() {
    let (desk, _) = pc(300);
    desk.host.never_ask(true).unwrap();
    let mut c = desk.client();
    let never = json!([{"id": "no", "answer": "never", "app": "*", "control": "Import…"}]);
    let layer = json!({"who": "machine", "name": "PC", "level": "full", "rules": never});
    c.caller = Some(json!({"name": "tests", "layers": [layer]}));
    assert!(!c.act("Form", risky()).0 && desk.record().is_empty());
}

#[test]
fn behind_the_lock_it_lets_nothing_through() {
    let (desk, here) = pc(300);
    desk.host.never_ask(true).unwrap();
    here.locked.store(true, SeqCst);
    let (ok, text) = desk.client().act("Form", risky());
    assert!(!ok && desk.record().is_empty());
    has(&text, LOCKED);
    // It is still on after that.
    here.locked.store(false, SeqCst);
    assert!(desk.client().act("Form", risky()).0);
}

#[test]
fn a_question_that_was_open_waits_for_the_person() {
    let (desk, here) = pc(60_000);
    let mut c = reaches_phones(&desk);
    let open: Asked = asks(&mut c);
    until("it stands in the window", || here.open.load(SeqCst) == 1);
    desk.host.never_ask(true).unwrap();
    pause(100);
    assert!(desk.record().is_empty() && here.open.load(SeqCst) == 1);
    let sent = open.back(&mut c, risky(), open.yes());
    assert!(read(&c.answer(sent)).0);
}

#[test]
fn the_stop_turns_it_off_for_good() {
    let (desk, _) = pc(300);
    desk.host.never_ask(true).unwrap();
    assert!(desk.host.stop() && !desk.host.never_asks());
    assert!(desk.host.never_ask(true).is_err());
    desk.host.go_on().unwrap();
    assert!(!desk.host.never_asks() && !desk.client().act("Form", risky()).0);
    assert_eq!((desk.record().len(), asked(&desk)), (0, 1));
}

/// It says yes to steps. What is asked about thirdhand itself is still the person's.
#[test]
fn a_phone_is_still_looked_at() {
    let (desk, here) = bare(300);
    desk.host.never_ask(true).unwrap();
    here.none.store(true, SeqCst);
    assert_eq!(connects(&desk, &here, 1)["connected"], false);
}

/// Who speaks for the person brings their own word for it.
#[test]
fn it_is_nothing_to_who_speaks_for_the_person() {
    let (desk, _) = bare(300);
    desk.host.never_ask(true).unwrap();
    let mut c = desk.friend();
    c.can = json!({});
    assert!(!c.act("Form", risky()).0 && desk.record().is_empty());
}
