//! A build gets to Apple once, whatever happens on the way.

use std::fs;

use app_store::brief::Brief;
use app_store::project::{Place, wanted};

use crate::bench::{Desk, Ran};
use crate::secrets::clean;
use asc::api::{Fake, Fault};

/// A desk with a package that `build` has made.
pub(crate) fn built() -> Desk {
    let desk = Desk::new();
    package(&desk, "the app, and enough of it to be sent in two parts");
    desk
}

pub(crate) fn package(desk: &Desk, content: &str) {
    let brief = Brief::read(&fs::read_to_string(desk.dir.join("brief.toml")).unwrap()).unwrap();
    let place = Place::of(&wanted(&brief), &desk.dir);
    fs::create_dir_all(place.export()).unwrap();
    fs::write(place.export().join("Notes.ipa"), content).unwrap();
    place.keep(&wanted(&brief)).unwrap();
}

fn count(fake: &Fake, kind: &str) -> usize {
    fake.store.borrow().all(kind).count()
}

/// One upload, one file, one build.
#[track_caller]
fn once(fake: &Fake, ran: &Ran) {
    let counts = ["buildUploads", "buildUploadFiles", "builds"].map(|k| count(fake, k));
    assert_eq!(counts, [1, 1, 1], "{}", ran.said);
    assert_eq!(*fake.trespasses.borrow(), Vec::<String>::new());
}

#[test]
fn a_build_is_uploaded_once_and_seen_as_processed() {
    let (desk, fake) = (built(), Fake::new());
    once(&fake, &desk.run("upload", &fake).ends(0, "at Apple and processed. It was uploaded now"));
    let writes = fake.writes().len();
    once(&fake, &desk.run("upload", &fake).ends(0, "It was there already"));
    assert_eq!(fake.writes().len(), writes);
    // The version can carry it now.
    desk.run("fill", &fake).ends(0, "read back from Apple");
}

#[test]
fn a_fault_at_any_write_never_makes_a_second_upload() {
    let faults = [
        Fault::LostAfter,
        Fault::LostBefore,
        Fault::DoneBut500,
        Fault::NotSent,
        Fault::Status(429),
        Fault::Status(503),
    ];
    for fault in faults {
        for at in ["POST /v1/buildUploads", "POST /v1/buildUploadFiles", "PATCH /v1/buildUploadFiles", "PUT "]
        {
            for lag in [0, 3] {
                let (desk, mut fake) = (built(), Fake::new());
                fake.lag = lag;
                fake.fault(at, 0, 1, fault);
                let ran = desk.run("upload", &fake);
                clean(&ran);
                // What never arrived isn't begun again by itself: the person looks, then runs it again.
                let gone = matches!(fault, Fault::LostBefore | Fault::Status(503)) && at.starts_with("POST");
                let ran = if gone {
                    ran.ends(3, "it looks first");
                    desk.run("upload", &fake)
                } else {
                    ran
                };
                once(&fake, &ran.ends(0, "at Apple and processed"));
            }
        }
    }
}

#[test]
fn a_refused_build_is_said_with_apples_reason_and_a_new_one_can_follow() {
    let (desk, mut fake) = (built(), Fake::new());
    fake.refuses = Some("Missing Info.plist value CFBundleIconName");
    desk.run("upload", &fake).ends(1, "Missing Info.plist value CFBundleIconName");
    assert_eq!(count(&fake, "builds"), 0);
    // The same bytes would be refused again.
    fake.refuses = None;
    desk.run("upload", &fake).ends(1, "this very package, before: Missing Info.plist value CFBundleIconName");
    assert_eq!(count(&fake, "buildUploads"), 1);
    package(&desk, "the app, mended this time");
    desk.run("upload", &fake).ends(0, "Apple refused another package of this number before");
    assert_eq!((count(&fake, "buildUploads"), count(&fake, "builds")), (2, 1));
}

#[test]
fn slow_work_ends_with_run_it_again() {
    let (desk, mut fake) = (built(), Fake::new());
    fake.slow = 300;
    let ran = desk.run("upload", &fake).ends(1, "won't be uploaded twice");
    assert_eq!(ran.said.matches("Apple is working on build 57").count(), 1, "said once");
    once(&fake, &desk.run("upload", &fake).ends(0, "It was there already"));
}

#[test]
fn only_what_was_built_for_this_brief_is_uploaded() {
    let fake = Fake::new();
    Desk::new().run("upload", &fake).ends(1, "Run app-store build first");
    let desk = built();
    let made = desk.dir.join("made/IOS-1.1-57");
    fs::write(made.join("export/Notes.ipa"), "something else").unwrap();
    desk.run("upload", &fake).ends(2, "its package was changed since");
    let desk = built();
    let receipt = desk.dir.join("made/IOS-1.1-57/made.json");
    let text = fs::read_to_string(&receipt).unwrap();
    fs::write(receipt, text.replace("com.example.notes", "com.example.notes.pro")).unwrap();
    desk.run("upload", &fake).ends(2, "of com.example.notes.pro");
    Desk::new()
        .with("build = \"57\"\n", "")
        .run("upload", &fake)
        .ends(2, "release.build: which build number?");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

#[test]
fn another_package_under_a_used_number_isnt_taken_for_done() {
    let (desk, fake) = (built(), Fake::new());
    desk.run("upload", &fake).ends(0, "");
    package(&desk, "built again, after a change");
    desk.run("upload", &fake).ends(1, "another package than the one here");
    // A build that came some other way: the person has to know it.
    desk.run("upload", &crate::bench::apple()).ends(4, "can't be told: Apple shows no file");
    fs::remove_dir_all(desk.dir.join("made")).unwrap();
    let writes = fake.writes().len();
    desk.run("upload", &fake).ends(4, "can't be told: there is no package here");
    assert_eq!(fake.writes().len(), writes);
}

#[test]
fn a_connection_that_goes_and_stays_away_ends_with_not_knowing() {
    let (desk, fake) = (built(), Fake::new());
    fake.fault("PATCH ", 0, 1, Fault::LostAfter);
    // Every look after that fails too.
    fake.fault("GET ", 8, 99, Fault::NotSent);
    let ran = desk.run("upload", &fake);
    assert!(fake.writes().len() == 3, "{:?}\n{}", fake.log.borrow(), ran.said);
    ran.ends(3, "After that: ");
}

#[test]
fn a_look_that_doesnt_show_the_lost_write_doesnt_settle_it() {
    for at in ["POST /v1/buildUploads", "POST /v1/buildUploadFiles", "PATCH "] {
        let mut ends = Vec::new();
        // The looks before the write differ in number, so the connection goes for good after each of them in turn.
        for looks in 1..24 {
            let (desk, mut fake) = (built(), Fake::new());
            fake.lag = 2;
            fake.fault(at, 0, 1, Fault::LostAfter);
            fake.fault("GET ", looks, 99, Fault::NotSent);
            let ran = desk.run("upload", &fake);
            let lost = ran.said.contains("Looking at what Apple has");
            // Once Apple shows that it arrived, and the next step was done, a later failure is only a failure.
            let next = !fake.writes().last().is_some_and(|w| w.starts_with(at));
            let place = at.ends_with("Uploads") && ran.said.contains("sending ");
            let shown =
                place || next || ran.said.contains("Apple has build") || ran.said.contains("is working on");
            let code = if lost && !shown { 3 } else { 1 };
            assert!([0, code].contains(&ran.code), "{at} {looks}\n{}", ran.said);
            ends.push(ran.code);
        }
        assert!(ends.contains(&3), "{at} was never lost: {ends:?}");
    }
}

#[test]
fn a_refused_package_that_cant_be_told_apart_is_said_so() {
    let (desk, mut fake) = (built(), Fake::new());
    fake.refuses = Some("a reason");
    desk.run("upload", &fake).ends(1, "a reason");
    fake.refuses = None;
    fake.store.borrow_mut().things.retain(|t| t.kind != "buildUploadFiles");
    desk.run("upload", &fake).ends(0, "Whether it was the one here can't be told");
}

#[test]
fn a_place_that_holds_another_file_is_the_persons() {
    let (desk, fake) = (built(), Fake::new());
    fake.fault("PUT ", 0, 99, Fault::NotSent);
    desk.run("upload", &fake).ends(1, "didn't get to Apple");
    package(&desk, "a second build with the same number");
    let fake = {
        let next = Fake::new();
        next.store.replace(fake.store.take());
        next
    };
    desk.run("upload", &fake).ends(4, "begun with another file");
    package(&desk, "the app, and enough of it to be sent in two parts");
    once(&fake, &desk.run("upload", &fake).ends(0, "at Apple and processed"));
}
