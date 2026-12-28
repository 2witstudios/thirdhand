//! The second look: what was tried against the new shape and didn't work.

use std::fs;
use std::sync::Barrier;

use asc::api::{Fake, Fault};
use serde_json::{Value, json};

use crate::bench::{Desk, apple};
use crate::harness::{
    Client, back, call, describe, description, filled, line, message, no, once, quiet, set, set_version, yes,
};

/// Five groups with long names, so that the question comes in parts.
fn many() -> (Desk, Fake) {
    let names: Vec<String> =
        (1..=5).map(|n| format!("The testers of the {n}. evening class in town")).collect();
    let fake = apple();
    {
        let mut store = fake.store.borrow_mut();
        let one = store.all("betaGroups").find(|g| g.app == asc::api::store::OURS).unwrap().clone();
        for name in &names {
            let mut about = Value::Object(one.attributes.clone());
            about["name"] = json!(name);
            store.add(&one.app, "betaGroups", about, Value::Object(one.links.clone()));
        }
    }
    let desk = Desk::new().with("[\"Friends\"]", &json!(names).to_string());
    (desk, fake)
}

/// Yes to all parts but one, which gets each kind of answer that isn't a yes.
#[test]
fn a_yes_to_some_parts_is_none() {
    let others = [
        json!({"action": "decline", "_meta": {"dev.purepoint/answered-by": "person"}}),
        json!({"action": "cancel"}),
        json!({"action": "accept", "content": {"allow": "once"}}),
        json!({"action": "accept", "content": {}, "_meta": {"dev.purepoint/answered-by": "person"}}),
        json!({"action": "cancel", "_meta": {"dev.purepoint/unanswered": "timeout"}}),
        Value::Null,
    ];
    let (desk, fake) = many();
    let parts = Client::new(fake).run(&desk, "fill", &mut yes).asked.len();
    assert!(parts > 1, "{parts}");
    for answer in &others {
        for at in 0..parts {
            let (desk, fake) = many();
            let mut client = Client::new(fake);
            let mut n = 0;
            let told = client.run(&desk, "fill", &mut |q| {
                n += 1;
                if n == at + 1 { answer.clone() } else { yes(q) }
            });
            assert_eq!(
                (told.asked.len(), client.apple.writes().len()),
                (at + 1, 0),
                "{answer} {}",
                told.said
            );
        }
    }
}

/// Yes to the first part, then a cancel, an end of the line, or the first yes once more.
#[test]
fn no_way_past_the_second_part() {
    for how in ["cancel", "gone", "again"] {
        let (desk, fake) = many();
        let mut client = Client::new(fake);
        let fill = call(&desk, "fill");
        client.say(&line(1, &fill));
        let first = client.hear()["result"].take();
        assert!(message(&first).contains("(1 of "));
        client.say(&line(2, &back(&fill, &first, &yes(""))));
        let second = client.hear()["result"].take();
        assert!(message(&second).contains("(2 of "));
        let apple = client.apple.clone();
        match how {
            "cancel" => {
                client.say(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                    "params": {"requestId": 2}}));
                std::thread::sleep(std::time::Duration::from_millis(300));
                client.say(&line(3, &back(&fill, &second, &yes(""))));
                client.hear();
            }
            "gone" => drop(client),
            _ => {
                client.say(&line(3, &back(&fill, &first, &yes(""))));
                assert!(client.hear()["error"].is_object());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(apple.writes(), Vec::<String>::new(), "{how}");
    }
}

/// Whatever somebody writes while the question is open, and that isn't empty, stays.
#[test]
fn a_text_typed_meanwhile_stays() {
    let desk = quiet();
    let fake = filled(&desk);
    set(&fake, "appStoreReviewDetails", "contactFirstName", &json!("Eve"));
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let mut once = once();
    let told = client.run(&desk, "fill", &mut |q| {
        describe(&apple.fake(), "Typed meanwhile.");
        once(q)
    });
    assert_eq!(description(&apple.fake()), "Typed meanwhile.", "{}", told.said);
}

/// The way out is changed after the yes to `submit`, at each request that follows.
#[test]
fn a_release_changed_after_the_yes_isnt_submitted() {
    let desk = quiet();
    for at in 0..3 {
        let mut client = Client::new(filled(&desk));
        let apple = client.apple.clone();
        let told = client.run(&desk, "submit", &mut |q| {
            let mut n = 0;
            apple.before(move |r, fake| {
                n += u32::from(r.method == "POST");
                if n == at {
                    set_version(fake, "releaseType", json!("AFTER_APPROVAL"));
                    set_version(fake, "earliestReleaseDate", Value::Null);
                }
            });
            yes(q)
        });
        assert_eq!(told.asked.len(), 1);
        assert!(client.apple.fake().submitted.borrow().is_empty(), "{at}: {}", told.said);
    }
}

/// Two copies of the tool with one folder, both asked, both answered yes, in the same second of their clocks. Neither
/// writes before both have looked for the last time: else one could find nothing left to replace, and rightly keep nothing.
#[test]
fn two_copies_at_once_keep_both_and_replace_nothing_unkept() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, "Typed on the website.");
    let mut one = Client::new(fake);
    let mut two = one.beside();
    assert!(one.apple.writes_meet.set(Barrier::new(2)).is_ok());
    let fill = call(&desk, "fill");
    let asked = [&mut one, &mut two].map(|c| {
        c.say(&line(1, &fill));
        c.hear()["result"].take()
    });
    for (c, asked) in [&mut one, &mut two].into_iter().zip(&asked) {
        c.say(&line(2, &back(&fill, asked, &yes(""))));
    }
    let said = [one.hear(), two.hear()];
    let kept = one.kept();
    // Each has a file of its own.
    assert_eq!(kept.matches("Typed on the website.").count(), 2, "{said:?}");
    assert!(kept.lines().all(|l| serde_json::from_str::<Value>(l).is_ok()));
    let parts = fs::read_dir(&one.keeps).unwrap().flatten();
    assert!(parts.map(|f| f.path()).all(|p| p.extension().unwrap() == "jsonl"));
}

/// Two copies of the tool, both with a yes to `submit`: at the same moment, and when the other is done already.
#[test]
fn two_copies_at_once_submit_once() {
    let desk = quiet();
    for together in [true, false] {
        let mut one = Client::new(filled(&desk));
        let mut two = one.beside();
        let submit = call(&desk, "submit");
        let asked = [&mut one, &mut two].map(|c| {
            c.say(&line(1, &submit));
            c.hear()["result"].take()
        });
        one.say(&line(2, &back(&submit, &asked[0], &yes(""))));
        let first = (!together).then(|| one.hear());
        let before = one.apple.writes();
        two.say(&line(2, &back(&submit, &asked[1], &yes(""))));
        let said = [first.unwrap_or_else(|| one.hear()), two.hear()];
        assert_eq!(one.apple.fake().submitted.borrow().len(), 1, "{said:?}");
        // Apple would refuse the second one. It isn't even sent.
        assert!(together || one.apple.writes() == before, "{said:?}\n{:?}", one.apple.writes());
    }
}

/// Each write of a `fill` lost in turn, arrived or not. What is said at the end is what Apple has.
#[test]
fn a_lost_write_is_never_told_as_nothing() {
    for fault in [Fault::LostAfter, Fault::DoneBut500, Fault::LostBefore] {
        for at in 0..12 {
            let desk = Desk::new();
            let fake = apple();
            fake.fault("P", at, 1, fault);
            let mut client = Client::new(fake);
            let told = client.run(&desk, "fill", &mut yes);
            let writes = client.apple.writes().len();
            assert!(
                writes == 0
                    || !(told.said.contains("Nothing was changed") || told.said.contains("Nothing was sent")),
                "{at}: {}",
                told.said
            );
            assert_eq!(told.asked.iter().filter(|q| q.contains("1 of") || !q.contains(" of ")).count(), 1);
        }
    }
}

/// A folder of the tool that anybody can open, or a file in its place: no picture goes, and nobody is asked.
#[test]
fn no_picture_goes_without_a_folder_of_its_own() {
    use std::os::unix::fs::PermissionsExt as _;
    let desk = quiet();
    let mut client = Client::new(apple());
    fs::create_dir_all(&client.keeps).unwrap();
    // The folder around it is as it should be.
    fs::set_permissions(client.keeps.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(&client.keeps, fs::Permissions::from_mode(0o777)).unwrap();
    let told = client.run(&desk, "fill", &mut no);
    assert_eq!((told.asked.len(), client.apple.writes().len()), (0, 0), "{}", told.said);
}

/// The same for `submit`, `store` and `upload`: every write lost, in each way.
#[test]
fn a_lost_write_is_never_told_as_nothing_elsewhere() {
    for command in ["submit", "store", "upload"] {
        for fault in [Fault::LostAfter, Fault::DoneBut500, Fault::LostBefore, Fault::Late(3)] {
            for at in 0..6 {
                let desk = quiet();
                let fake = if command == "upload" {
                    crate::harness::package(&desk, "a package");
                    Fake::new()
                } else {
                    filled(&desk)
                };
                let desk =
                    if command == "store" { desk.with("price = \"0\"", "price = \"4.99\"") } else { desk };
                fake.fault("P", at, 1, fault);
                let mut client = Client::new(fake);
                let told = client.run(&desk, command, &mut yes);
                let writes = client.apple.writes().len();
                // `submit` compares first, and has changed nothing until then.
                let before = if command == "submit" { "Nothing was changed. Not submitted." } else { "-" };
                let after = told.said.replacen(before, "", 1);
                let nothing = ["Nothing was", "submitted nothing"].iter().any(|n| after.contains(n));
                assert!(writes == 0 || !nothing, "{command} {at}: {writes} {}", told.said);
                assert_eq!(told.asked.len(), 1, "{command} {at}: {:?}\n{}", told.asked, told.said);
            }
        }
    }
}
