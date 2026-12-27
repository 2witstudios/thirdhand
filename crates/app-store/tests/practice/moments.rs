//! Bad moments: a connection lost at every point there is, limits, a key that ends, an agreement.

use crate::bench::{Desk, Ran, apple, result};
use crate::fake::{Fake, Fault};

/// A run without trouble: what it leaves, and each write it made.
fn calm(desk: &Desk) -> (Vec<String>, Vec<String>) {
    let fake = apple();
    desk.run("fill", &fake).ends(0, "");
    (result(&fake), fake.writes())
}

/// Every write of a run in turn meets a fault. The end has to be the same, with nothing twice.
fn at_every_write(fault: Fault, sent: usize) {
    let desk = Desk::new();
    let (good, writes) = calm(&desk);
    assert!(writes.len() > 20, "{writes:?}");
    for method in ["POST", "PATCH"] {
        for n in 0..writes.iter().filter(|w| w.starts_with(method)).count() {
            let fake = apple();
            fake.fault(&format!("{method} "), u32::try_from(n).unwrap(), 1, fault);
            let ran = desk.run("fill", &fake).ends(0, "read back from Apple");
            assert_eq!(result(&fake), good, "{method} {n}\n{}", ran.said);
            assert!(fake.writes().len() <= writes.len() + sent, "{method} {n}: {:?}", fake.writes());
        }
    }
}

#[test]
fn a_connection_lost_after_any_write_arrived() {
    at_every_write(Fault::LostAfter, 0);
}

#[test]
fn a_connection_lost_before_any_write_arrived() {
    // One more: a picture placed after the others has to be put in order.
    at_every_write(Fault::LostBefore, 1);
}

#[test]
fn apple_answers_500_to_a_write_it_did() {
    at_every_write(Fault::DoneBut500, 0);
}

#[test]
fn no_connection_or_a_limit_at_any_write() {
    at_every_write(Fault::NotSent, 0);
    at_every_write(Fault::Status(429), 1);
}

#[test]
fn a_lost_write_that_shows_only_later_is_not_sent_again() {
    let (desk, mut fake) = (Desk::new(), apple());
    fake.lag = 3;
    desk.run("fill", &fake).ends(0, "read back from Apple");
    let (good, writes) = calm(&desk);
    assert_eq!(result(&fake), good);
    for n in 0..writes.iter().filter(|w| w.starts_with("POST")).count() {
        let mut fake = apple();
        fake.lag = 3;
        fake.fault("POST ", u32::try_from(n).unwrap(), 1, Fault::LostAfter);
        desk.run("fill", &fake).ends(0, "read back from Apple");
        assert_eq!(result(&fake), good, "POST {n}");
    }
}

#[test]
fn a_connection_that_stays_bad_ends_with_not_knowing() {
    let (desk, fake) = (Desk::new(), apple());
    fake.fault("POST /v1/appStoreVersions", 0, 99, Fault::LostBefore);
    let ran = desk.run("fill", &fake).ends(3, "Nobody knows whether this arrived: POST /v1/appStoreVersions");
    assert!(ran.said.contains("Looking at what Apple has"), "{}", ran.said);
    assert!(!fake.writes().iter().any(|w| w.contains("appStoreVersion")), "{:?}", fake.writes());
}

#[test]
fn a_run_that_stopped_halfway_is_finished_by_the_next() {
    let desk = Desk::new();
    let (good, writes) = calm(&desk);
    for n in 0..u32::try_from(writes.len()).unwrap() {
        let fake = apple();
        // Everything after the first n writes is refused, as if the machine had stopped there.
        fake.fault("PATCH ", n / 2, 99, Fault::Status(422));
        fake.fault("POST ", n / 2, 99, Fault::Status(422));
        desk.run("fill", &fake);
        let rest = apple();
        rest.store.replace(fake.store.take());
        desk.run("fill", &rest).ends(0, "read back from Apple");
        assert_eq!(result(&rest), good, "{n}");
    }
}

#[test]
fn a_file_that_gets_lost_on_the_way_is_sent_again() {
    let (desk, fake) = (Desk::new(), apple());
    fake.fault("PUT ", 1, 2, Fault::Status(503));
    fake.fault("PUT ", 0, 1, Fault::LostBefore);
    desk.run("fill", &fake).ends(0, "read back from Apple");
}

#[test]
fn a_token_that_ended_is_renewed_and_a_revoked_key_is_the_persons() {
    let (desk, fake) = (Desk::new(), apple());
    fake.fault("GET /v1/apps/1001/appInfos", 0, 1, Fault::Status(401));
    desk.run("fill", &fake).ends(0, "read back from Apple");
    let fake = apple();
    fake.fault("GET ", 0, 99, Fault::Status(401));
    desk.run("fill", &fake).ends(4, "Apple doesn't accept this key");
    assert_eq!(fake.log.borrow().len(), 2, "a revoked key isn't tried again and again");
}

#[test]
fn a_moment_of_not_found_or_trouble_at_apple_is_waited_out() {
    let desk = Desk::new();
    for status in [404, 503] {
        let fake = apple();
        fake.fault("GET /v1/apps/1001/appStoreVersions", 0, 2, Fault::Status(status));
        desk.run("fill", &fake).ends(0, "read back from Apple");
    }
}

#[test]
fn a_moment_of_not_found_is_not_taken_for_nothing() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "read back from Apple");
    fake.fault("/appStoreVersionPhasedRelease", 0, 1, Fault::Status(404));
    fake.fault("/appStoreReviewDetail", 0, 1, Fault::Status(404));
    desk.with("phased = true", "phased = false").run("compare", &fake).ends(1, "differs phased");
}

#[test]
fn one_refusal_doesnt_keep_the_rest_from_being_done() {
    let (desk, fake) = (Desk::new(), apple());
    fake.fault("POST /v1/appStoreReviewDetails", 0, 9, Fault::Status(422));
    let ran = desk.run("fill", &fake).ends(1, "refused review first name");
    assert!(ran.said.contains("same    build") && ran.said.contains("same    phased"), "{}", ran.said);
    assert!(ran.said.contains("then    TestFlight group Friends"), "testers wait for the rest: {}", ran.said);
    assert_eq!(fake.writes().iter().filter(|w| w.contains("ReviewDetails")).count(), 1);
}

#[test]
fn a_missing_agreement_and_a_small_role_are_the_persons() {
    let (desk, fake) = (Desk::new(), apple());
    fake.fault("POST /v1/appStoreVersions", 0, 1, Fault::Agreement);
    desk.run("fill", &fake).ends(4, "The Account Holder has to accept it");
    let fake = apple();
    fake.fault("POST /v1/appStoreVersions", 0, 1, Fault::Status(403));
    desk.run("fill", &fake).ends(4, "It needs App Manager");
}

#[test]
fn a_limit_that_doesnt_end_is_said() {
    let (desk, fake) = (Desk::new(), apple());
    fake.fault("GET ", 5, 99, Fault::Status(429));
    let Ran { code, said } = desk.run("compare", &fake).ends(1, "Apple's limit on requests is used up");
    assert_eq!((code, said.matches("Gave up after 6 tries").count()), (1, 1));
}

#[test]
fn slow_work_at_apple_is_waited_for() {
    let (desk, mut fake) = (Desk::new(), apple());
    fake.slow = 20;
    desk.run("fill", &fake).ends(0, "read back from Apple");
    let mut fake: Fake = apple();
    fake.slow = 10_000;
    desk.run("fill", &fake).ends(1, "Apple is working on it");
}
