//! Submitting for review: once, the right version, and only what was compared, whatever happens on the way.

use asc::api::store::{NEIGHBOUR, OURS};
use asc::api::{Fake, Fault};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, apple};
use crate::secrets::clean;

/// An account in which the whole brief is filled in, and the code to submit it.
pub(crate) fn ready(desk: &Desk) -> (Fake, String) {
    let fake = apple();
    desk.run("fill", &fake).ends(0, "Not submitted.");
    let ran = desk.run("submit", &fake).ends(1, "submits exactly this, once");
    fake.log.borrow_mut().clear();
    (fake, ran.code_said())
}

/// Another account just like it.
pub(crate) fn copy(of: &Fake) -> Fake {
    let fake = apple();
    fake.store.replace(of.store.borrow().clone());
    fake
}

/// The brief's version with the brief's build, sent to App Review once, and nothing of anyone else's.
#[track_caller]
pub(crate) fn once(fake: &Fake, about: &str) {
    fake.settle();
    let version = {
        let store = fake.store.borrow();
        let ours = |t: &&asc::api::store::Thing| t.app == OURS && t.text("versionString") == "1.1";
        let version = store.all("appStoreVersions").find(ours).unwrap();
        assert_eq!(version.text("appVersionState"), "WAITING_FOR_REVIEW", "{about}");
        let build = store.all("builds").find(|b| b.id == version.linked("build")).unwrap();
        assert_eq!(build.text("version"), "57", "{about}");
        format!("{} {}", version.id, build.id)
    };
    assert_eq!(*fake.submitted.borrow(), [version], "{about}");
    assert_eq!(*fake.trespasses.borrow(), Vec::<String>::new(), "{about}");
    assert!(!fake.store.borrow().all("reviewSubmissions").any(|s| s.app == NEIGHBOUR), "{about}");
}

/// Runs it again with the same code, as whoever got exit code 3 or a crash does, until it says how it stands.
#[track_caller]
fn finish(desk: &Desk, code: &str, fake: &Fake, about: &str) {
    for _ in 0..3 {
        let ran = desk.submit(code, fake);
        assert!([0, 3].contains(&ran.code), "{about}: {}", ran.said);
        if ran.code == 0 {
            ran.ends(0, "is WAITING_FOR_REVIEW at Apple. Submission reviewSubmissions-");
            return;
        }
    }
    panic!("{about}: still not submitted");
}

/// How many requests a run without trouble makes.
pub(crate) fn calm(desk: &Desk, fake: &Fake, code: &str) -> u32 {
    let fake = copy(fake);
    desk.submit(code, &fake)
        .ends(0, "Submitted: com.example.notes 1.1 build 57 is WAITING_FOR_REVIEW at Apple");
    once(&fake, "calm");
    assert_eq!(fake.writes().len(), 3, "{:?}", fake.writes());
    u32::try_from(fake.log.borrow().len()).unwrap()
}

#[test]
fn it_is_named_first_and_submitted_only_with_its_code() {
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    let ran =
        desk.run("submit", &fake).ends(1, "submit  com.example.notes 1.1 build 57, for IOS. After approval");
    assert!(
        ran.said.contains("goes out: SCHEDULED, not before 2027-01-10") && ran.said.contains("App Privacy"),
        "{}",
        ran.said
    );
    desk.submit("00000000", &fake).ends(1, "The code is for something else");
    assert_eq!(fake.writes(), Vec::<String>::new());
    clean(&desk.submit(&code, &fake).ends(0, "sent 2026-12-26T09:00:00Z."));
    once(&fake, "");
    // Again, with the code and without: Apple's status, and nothing sent.
    let writes = fake.writes();
    desk.submit(&code, &fake).ends(0, "is WAITING_FOR_REVIEW at Apple");
    desk.run("submit", &fake).ends(0, "is WAITING_FOR_REVIEW at Apple");
    assert_eq!(fake.writes(), writes);
}

/// Every request in turn meets this fault, on a strict Apple and on one that lets everything through twice.
fn at_any_request(fault: Fault) -> u32 {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let requests = calm(&desk, &before, &code);
    for n in 0..requests {
        for lenient in [false, true] {
            let mut fake = copy(&before);
            fake.lenient = lenient;
            fake.fault("", n, 1, fault);
            let about = format!("{fault:?} at {n}, lenient: {lenient}");
            finish(&desk, &code, &fake, &about);
            once(&fake, &about);
        }
    }
    requests * 2
}

#[test]
fn a_fault_at_any_request_never_makes_two() {
    let faults = [
        Fault::LostAfter,
        Fault::LostBefore,
        Fault::DoneBut500,
        Fault::NotSent,
        Fault::Status(429),
        Fault::Status(503),
        Fault::Late(2),
        Fault::Late(40),
        Fault::Late(150),
        Fault::Late(300),
    ];
    let tried: u32 = std::thread::scope(|scope| {
        let all = faults.map(|f| scope.spawn(move || at_any_request(f)));
        all.into_iter().map(|t| t.join().unwrap()).sum()
    });
    println!("{tried} faults, one submission each");
    assert!(tried >= 50, "{tried}");
}

/// The machine or the connection is gone from one request on. The next run finishes it.
#[test]
fn a_run_that_ended_anywhere_is_finished_by_the_next() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for n in 0..calm(&desk, &before, &code) {
        for last in [Fault::NotSent, Fault::LostAfter, Fault::LostBefore] {
            let mut fake = copy(&before);
            fake.lenient = true;
            fake.fault("", n, 1, last);
            fake.fault("", n, u32::MAX, Fault::NotSent);
            let ran = desk.submit(&code, &fake);
            let about = format!("{last:?} from {n}: {}", ran.said);
            assert_ne!(ran.code, 0, "{about}");
            assert!(ran.code == 3 || fake.submitted.borrow().is_empty(), "{about}");
            let mut next = copy(&fake);
            next.lenient = true;
            next.submitted = fake.submitted.clone();
            finish(&desk, &code, &next, &about);
            once(&next, &about);
        }
    }
}

/// Every read after a write shows the time before it, for a while: neither missing things nor old states mislead it.
#[test]
fn a_look_into_the_past_is_waited_out() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for stale in [1, 2, 3, 4, 5, 7, 12, 30, 90] {
        for fault in [None, Some(Fault::LostAfter), Some(Fault::Late(3))] {
            for write in 0..3 {
                let mut fake = copy(&before);
                (fake.stale, fake.lenient) = (stale, true);
                let methods = ["POST /v1/reviewSubmissions", "POST /v1/reviewSubmissionItems", "PATCH "];
                if let Some(fault) = fault {
                    fake.fault(methods[write], 0, 1, fault);
                }
                let about = format!("{stale} {fault:?} {write}");
                finish(&desk, &code, &fake, &about);
                once(&fake, &about);
            }
        }
    }
}

#[test]
fn lists_that_lag_are_waited_for() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for lag in [1, 3, 8] {
        let mut fake = copy(&before);
        (fake.lag, fake.lenient) = (lag, true);
        finish(&desk, &code, &fake, "");
        once(&fake, "");
    }
}

fn post(site: &Site, path: &str, said: &Value) -> Value {
    let (status, answer) = site.answer("POST", path, &[], said.to_string().as_bytes());
    assert_eq!(status, 200, "{path}: {answer}");
    answer
}

fn submission(site: &Site) -> Value {
    json!({ "submission": site.apple.store.borrow().all("reviewSubmissions").last().unwrap().id })
}

#[test]
fn a_yes_is_good_for_one_submission() {
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    let site = Site::new(fake, None);
    desk.submit(&code, &site.apple).ends(0, "Submitted: ");
    // The person takes it back on the website. The old code doesn't send it again.
    post(&site, "/do/remove-from-review", &submission(&site));
    let ran = desk.submit(&code, &site.apple).ends(1, "The code is for something else");
    assert!(ran.said.contains("submitted before and taken back"), "{}", ran.said);
    assert_eq!(site.apple.submitted.borrow().len(), 1);
    desk.submit(&ran.code_said(), &site.apple).ends(0, "Submitted: ");
    assert_eq!(site.apple.submitted.borrow().len(), 2);
    // A rejection is answered by the person.
    post(&site, "/practice/reject", &json!({}));
    desk.submit(&ran.code_said(), &site.apple).ends(4, "App Review rejected this version");
    assert_eq!(site.apple.submitted.borrow().len(), 2);
    post(&site, "/do/submit", &submission(&site));
    post(&site, "/practice/approve", &json!({}));
    desk.submit(&code, &site.apple).ends(0, "is READY_FOR_DISTRIBUTION at Apple. It was submitted before");
}

#[test]
fn the_code_is_for_this_brief_and_this_build() {
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    let desk = desk.with("Faster search.", "Better search.");
    desk.submit(&code, &fake).ends(1, "differs en-US whats_new");
    desk.run("fill", &fake).ends(0, "");
    desk.submit(&code, &fake).ends(1, "The code is for something else");
    assert!(fake.submitted.borrow().is_empty());
}

#[test]
fn nothing_is_submitted_that_isnt_as_the_brief_says() {
    let fake = apple();
    Desk::new().run("submit", &fake).ends(1, "Apple has no version 1.1 yet");
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    // A price, which `fill` doesn't write, keeps it back too.
    let dear = Desk::new().with("price = \"0\"", "price = \"4.99\"");
    dear.submit(&code, &fake).ends(1, "store   price");
    let open = Desk::new()
        .with("build = \"57\"\n", "")
        .with("leave = []", "leave = [\"build\", \"encryption\", \"testflight\"]");
    let open = open
        .with("[encryption]\nuses_non_exempt = false\n", "")
        .with("[testflight]\ngroups = [\"Friends\"]\n", "");
    open.submit(&code, &fake).ends(2, "release.build: which build");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

#[test]
fn what_someone_changed_after_the_yes_keeps_it_back() {
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    for words in fake.store.borrow_mut().things.iter_mut().filter(|t| t.text("whatsNew") == "Faster search.")
    {
        words.attributes.insert("whatsNew".to_owned(), json!("Someone typed this."));
    }
    desk.submit(&code, &fake).ends(1, "differs en-US whats_new");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

/// Only a status that is known to come after review says that review is over.
#[test]
fn a_status_nobody_knows_is_never_done() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let with = |status: Value| {
        let fake = copy(&before);
        for v in fake.store.borrow_mut().things.iter_mut().filter(|t| t.text("versionString") == "1.1") {
            v.attributes.insert("appVersionState".to_owned(), status.clone());
        }
        fake
    };
    for (status, says) in [
        (json!("ON_ITS_WAY_TO_MARS"), "ON_ITS_WAY_TO_MARS"),
        (json!(""), "no status"),
        (Value::Null, "no status"),
        (json!(7), "no status"),
    ] {
        for code in [None, Some(&code)] {
            let fake = with(status.clone());
            let ran = code.map_or_else(|| desk.run("submit", &fake), |c| desk.submit(c, &fake));
            let ran = ran.ends(4, "can't be told");
            assert!(ran.said.contains(says) && !ran.said.contains("submitted before"), "{}", ran.said);
            assert_eq!(fake.writes(), Vec::<String>::new());
        }
    }
    // The version is fine, and something beside it isn't, so it goes nowhere yet.
    desk.submit(&code, &with(json!("ACCEPTED"))).ends(4, "something else in its submission");
    for status in [
        "PENDING_APPLE_RELEASE",
        "PENDING_DEVELOPER_RELEASE",
        "PROCESSING_FOR_DISTRIBUTION",
        "READY_FOR_DISTRIBUTION",
        "REPLACED_WITH_NEW_VERSION",
    ] {
        desk.submit(&code, &with(json!(status)))
            .ends(0, &format!("is {status} at Apple. It was submitted before"));
    }
}

/// The version says that it is in a draft, and the draft doesn't show. Another one would be a second submission.
#[test]
fn a_draft_that_doesnt_show_isnt_made_again() {
    let desk = Desk::new();
    let (mut fake, code) = ready(&desk);
    fake.lenient = true;
    fake.fault("PATCH ", 0, 1, Fault::LostBefore);
    desk.submit(&code, &fake).ends(3, "the submission to App Review");
    let writes = fake.writes();
    let hide = |times| {
        for s in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "reviewSubmissions") {
            s.unseen = times;
        }
    };
    hide(1000);
    desk.submit(&code, &fake).ends(1, "Apple doesn't show the draft that this version is in");
    assert_eq!(fake.writes(), writes);
    hide(5);
    desk.submit(&code, &fake).ends(0, "Submitted: ");
    once(&fake, "");
}

#[test]
fn a_draft_with_other_things_is_the_persons() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let draft = |fake: &Fake| {
        let (app, about) = (
            json!({ "app": { "type": "apps", "id": OURS } }),
            json!({ "platform": "IOS", "state": "READY_FOR_REVIEW" }),
        );
        fake.store.borrow_mut().add(OURS, "reviewSubmissions", about, app)
    };
    let event = |fake: &Fake, draft: &str| {
        let of = json!({ "reviewSubmission": { "type": "reviewSubmissions", "id": draft } });
        fake.store.borrow_mut().add(
            OURS,
            "reviewSubmissionItems",
            json!({ "state": "READY_FOR_REVIEW" }),
            of,
        );
    };
    let fake = copy(&before);
    event(&fake, &draft(&fake));
    desk.submit(&code, &fake).ends(4, "a draft submission with other things in it");
    // An empty one is used, and one that gets something else in the meantime isn't sent.
    let fake = copy(&before);
    draft(&fake);
    desk.submit(&code, &fake).ends(0, "Submitted: ");
    assert_eq!(fake.writes().len(), 2);
    let fake = copy(&before);
    let id = draft(&fake);
    fake.fault("PATCH ", 0, 9, Fault::LostBefore);
    desk.submit(&code, &fake).ends(3, "the submission to App Review");
    event(&fake, &id);
    desk.submit(&code, &fake).ends(4, "which would be submitted with it");
    assert!(fake.submitted.borrow().is_empty());
}

#[test]
fn a_refusal_is_said_in_apples_words() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for (at, writes) in
        [("POST /v1/reviewSubmissions", 1), ("POST /v1/reviewSubmissionItems", 2), ("PATCH ", 3)]
    {
        let fake = copy(&before);
        fake.fault(at, 0, 9, Fault::Status(409));
        desk.submit(&code, &fake).ends(1, "Apple refused it: ");
        assert_eq!(fake.writes().len(), writes, "{at}");
        assert!(fake.submitted.borrow().is_empty());
    }
    let fake = copy(&before);
    fake.fault("PATCH ", 0, 1, Fault::Status(403));
    desk.submit(&code, &fake).ends(4, "It needs App Manager");
}
