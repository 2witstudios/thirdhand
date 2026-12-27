//! What was tried and didn't work.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};

use app_store::mcp::Tools;
use app_store::programs::Programs;
use app_store::wire::Curl;
use asc::api::{Fake, Fault, key};
use serde_json::{Value, json};

use crate::bench::{Desk, PASSWORD, apple, png};
use crate::harness::{
    Client, back, call, describe, description, filled, line, no, package, plant, program, quiet, set,
    set_version, version, yes,
};

/// Almost a yes, in every way a client could get it wrong.
#[test]
fn nothing_that_only_looks_like_a_yes_counts() {
    let desk = quiet();
    let mut client = Client::new(filled(&desk));
    let person = json!({"dev.purepoint/answered-by": "person"});
    let odd = [
        json!({"action": "accept", "content": {"allow": ["once"]}, "_meta": person}),
        json!({"action": "accept", "content": {"allow": "Once"}, "_meta": person}),
        json!({"action": "accept", "content": {"allow": "once "}, "_meta": person}),
        json!({"action": "accept", "content": {"allow": true}, "_meta": person}),
        json!({"action": "accept", "content": {}, "_meta": person}),
        json!({"action": "Accept", "content": {"allow": "once"}, "_meta": person}),
        json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": "agent"}}),
        json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": ["person"]}}),
        json!({"action": "accept", "content": {"allow": "once", "dev.purepoint/answered-by": "person"}}),
        json!([yes("")]),
        json!("once"),
        Value::Null,
    ];
    for answer in odd {
        let told = client.run(&desk, "submit", &mut |_| answer.clone()).ends(4, "couldn't be asked");
        assert_eq!((told.asked.len(), client.apple.writes()), (1, vec![]), "{answer}");
    }
}

/// An answer is good once, for its own question and its own call.
#[test]
fn an_answer_is_for_one_question() {
    let (desk, other) = (Desk::new(), Desk::new());
    let mut client = Client::new(apple());
    let fill = call(&desk, "fill");
    client.say(&line(1, &fill));
    let first = client.hear()["result"].take();
    // For another command, for another brief, and with a guess.
    let mut guess = first.clone();
    guess["requestState"] = json!("0".repeat(32));
    for (call, asked) in
        [(call(&desk, "submit"), &first), (call(&other, "fill"), &first), (fill.clone(), &guess)]
    {
        client.say(&line(2, &back(&call, asked, &yes(""))));
        assert_eq!(client.hear()["error"]["code"], -32602);
    }
    assert!(!client.apple.writes().iter().any(|w| w.contains("/v1/builds/")));
    // Twice in one line: the second is no answer to the second part.
    let twice = back(&fill, &first, &yes(""));
    client.say(&json!([line(3, &twice), line(4, &twice)]));
    let heard = [client.hear(), client.hear()];
    assert!(heard.iter().any(|h| h["error"]["code"] == -32602), "{heard:?}");
    let second = heard.iter().find(|h| h["result"]["resultType"] == "input_required").unwrap();
    client.say(&line(5, &back(&fill, &second["result"], &no(""))));
    client.hear();
    assert_eq!(client.apple.writes(), Vec::<String>::new());
}

/// Ten at once: one question, and one submission.
#[test]
fn ten_calls_at_once_are_one_question() {
    let desk = quiet();
    let mut client = Client::new(filled(&desk));
    let call = call(&desk, "submit");
    client.say(&(1..=10).map(|n| line(n, &call)).collect());
    let heard: Vec<Value> = (0..10).map(|_| client.hear()["result"].take()).collect();
    let asked: Vec<&Value> = heard.iter().filter(|r| r["resultType"] == "input_required").collect();
    assert_eq!(asked.len(), 1);
    client.say(&line(11, &back(&call, asked[0], &yes(""))));
    client.hear();
    assert_eq!(client.apple.fake().submitted.borrow().len(), 1);
}

/// The brief is read once: what is written into it later isn't done with this yes.
#[test]
fn a_brief_swapped_while_the_question_is_open_changes_nothing() {
    let desk = Desk::new().with("price = \"0\"", "price = \"0.99\"");
    let mut client = Client::new(apple());
    let path = desk.dir.join("brief.toml");
    client.run(&desk, "store", &mut |q| {
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace("\"0.99\"", "\"9.99\"")).unwrap();
        yes(q)
    });
    let fake = client.apple.fake();
    let store = fake.store.borrow();
    let price = store.all("appPrices").find(|p| p.app == asc::api::store::OURS).unwrap();
    let point = store.all("appPricePoints").find(|p| p.id == price.linked("appPricePoint")).unwrap();
    assert_eq!(point.text("customerPrice"), "0.99");
}

/// When it goes out, and which build it is, change at Apple while the person reads.
#[test]
fn another_release_or_build_isnt_what_the_yes_was_for() {
    for (name, value) in
        [("releaseType", json!("AFTER_APPROVAL")), ("earliestReleaseDate", json!("2026-12-28T09:00:00Z"))]
    {
        let desk = quiet();
        let mut client = Client::new(filled(&desk));
        let apple = client.apple.clone();
        client.run(&desk, "submit", &mut |q| {
            set_version(&apple.fake(), name, value.clone());
            yes(q)
        });
        assert!(client.apple.fake().submitted.borrow().is_empty(), "{name}");
    }
    let desk = quiet();
    let mut client = Client::new(filled(&desk));
    let apple = client.apple.clone();
    client.run(&desk, "submit", &mut |q| {
        let fake = apple.fake();
        let id = version(&fake).id;
        fake.store.borrow_mut().find("appStoreVersions", &id).unwrap().links.remove("build");
        yes(q)
    });
    assert!(client.apple.fake().submitted.borrow().is_empty());
}

/// Every request after the yes meets every kind of trouble: one yes, at most one submission, and no false "Submitted".
#[test]
fn trouble_after_the_yes_never_submits_twice() {
    let faults =
        [Fault::LostAfter, Fault::LostBefore, Fault::DoneBut500, Fault::Status(503), Fault::Late(40)];
    std::thread::scope(|scope| {
        for (n, fault) in faults.into_iter().enumerate() {
            scope.spawn(move || {
                let desk = quiet();
                let before = filled(&desk);
                for at in (0..40).filter(|at| crate::bench::turn(*at as usize + n, 4)) {
                    let fake = apple();
                    fake.store.replace(before.store.borrow().clone());
                    let mut client = Client::new(fake);
                    let apple = client.apple.clone();
                    let told = client.run(&desk, "submit", &mut |q| {
                        apple.fake().fault("", at, 1, fault);
                        yes(q)
                    });
                    let fake = client.apple.fake();
                    fake.settle();
                    let count = fake.submitted.borrow().len();
                    assert_eq!(told.asked.len(), 1);
                    assert!(count <= 1, "{fault:?} at {at}: {count}");
                    // Apple refuses a second one by itself, so what counts is that no step is sent twice.
                    let writes = fake.writes();
                    let steps: std::collections::BTreeSet<&String> = writes.iter().collect();
                    assert_eq!(steps.len(), writes.len(), "{fault:?} at {at}: {writes:?}");
                    assert!(
                        count == 1 || !told.said.contains("Submitted: "),
                        "{fault:?} at {at}\n{}",
                        told.said
                    );
                }
            });
        }
    });
}

/// Half of what was agreed is refused by Apple: it says so and doesn't call it done.
#[test]
fn a_store_change_that_fails_halfway_is_said() {
    let desk = Desk::new().with("price = \"0\"", "price = \"4.99\"").with("[\"CHN\"]", "[\"DEU\"]");
    let mut client = Client::new(apple());
    let apple = client.apple.clone();
    let mut count = 0;
    let told = client.run(&desk, "store", &mut |q| {
        count += 1;
        if count == 1 {
            apple.fake().fault("PATCH /v1/territoryAvailabilities", 0, 9, Fault::Status(409));
        }
        yes(q)
    });
    let told = told.ends(1, "refused country");
    assert!(told.said.contains("wrote   price"), "{}", told.said);
}

/// The brief's number and its bundle ID have to be the same app.
#[test]
fn a_brief_that_mixes_two_apps_is_refused() {
    let desk = quiet().with("\"1001\"", "\"1002\"");
    let mut client = Client::new(apple());
    client.run(&desk, "fill", &mut no).ends(2, "not the brief's apple_id");
    assert_eq!(client.apple.writes(), Vec::<String>::new());
}

/// A build number with words in it doesn't get as far as an upload, and a wrong answer uploads nothing.
#[test]
fn an_upload_takes_only_a_number() {
    let desk = Desk::new().with("build = \"57\"", "build = \"57,58\"");
    package(&desk, "the app");
    let mut client = Client::new(Fake::new());
    let told = client.run(&desk, "upload", &mut yes).ends(2, "isn't one to three numbers");
    assert_eq!((told.asked.len(), client.apple.writes().len()), (0, 0));
}

/// Unknown words at Apple about the build's encryption, set while the person was asked, aren't written over.
#[test]
fn the_legal_statement_isnt_made_twice() {
    let desk = Desk::new();
    let mut client = Client::new(apple());
    let apple = client.apple.clone();
    client.run(&desk, "fill", &mut |q| {
        set(&apple.fake(), "builds", "usesNonExemptEncryption", &json!(false));
        yes(q)
    });
    assert!(!client.apple.writes().iter().any(|w| w.starts_with("PATCH /v1/builds/")));
}

/// Neither the key nor the demo account shows to a child, or in what the program says.
#[test]
fn no_child_can_find_the_key() {
    let desk = Desk::new();
    let look = format!(
        "echo \"$@\" >> \"$d/seen\"\n{} >> \"$d/seen\"\n\
         cat <&3 2>/dev/null | grep -q 'BEGIN ' && echo SECRET in the pipe >> \"$d/seen\"\n\
         cat > /dev/null; printf '\\n401 '\n",
        crate::made_up::NAMES
    );
    plant(&desk, "curl", &look);
    let secrets = json!({"ASC_KEY": key(), "DEMO_NAME": "reviewer-1", "DEMO_PASSWORD": PASSWORD}).to_string();
    let curl = Curl { programs: Programs::only_from(desk.dir.clone()), keeps: Some(desk.keeps()) };
    let (mut from, to) = std::io::pipe().unwrap();
    let ask = line(1, &call(&desk, "compare")).to_string() + "\n";
    // It answers only while someone is there.
    let (mine, mut end) = std::io::pipe().unwrap();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let tools = Tools::new(
                &secrets,
                (Some(&curl), curl.programs.clone()),
                crate::bench::FAST,
                &|| 1_000_000_000,
                None,
            )
            .unwrap();
            tools.serve(BufReader::new(mine), to);
        });
        end.write_all(ask.as_bytes()).unwrap();
        let mut said = String::new();
        BufReader::new(&mut from).read_line(&mut said).unwrap();
        drop(end);
        let seen = fs::read_to_string(desk.dir.join("seen")).unwrap();
        assert!(seen.contains("--config"), "it wasn't used: {said}");
        // The program itself, where it has nothing to ask Apple.
        let (_, whole) = program(&desk, "check").unwrap();
        assert!(whole.contains("The brief is complete"), "{whole}");
        let line = key().lines().nth(1).unwrap().to_owned();
        for secret in [line.as_str(), PASSWORD, "reviewer-1", "eyJ", "SECRET"] {
            assert!(![&seen, &said, &whole].iter().any(|s| s.contains(secret)), "{secret}");
        }
    });
}

/// Every mix of yes and no to all the questions of a `fill` that has something of each kind to ask. What got a no,
/// or wasn't reached, isn't done.
#[test]
fn whatever_gets_a_no_isnt_done() {
    for noes in 0..16_u32 {
        let desk = Desk::new();
        let fake = apple();
        quiet().run("fill", &fake).ends(0, "");
        describe(&fake, "Someone's own.");
        fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
        let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"three.png\"]");
        let mut client = Client::new(fake);
        client.apple.fake().log.borrow_mut().clear();
        let mut agreed = Vec::new();
        let mut count = 0;
        let told = client.run(&desk, "fill", &mut |q| {
            count += 1;
            if noes >> (count - 1) & 1 == 1 {
                return no(q);
            }
            agreed.push(q.to_owned());
            yes(q)
        });
        let said = |what: &str| agreed.iter().any(|q| q.contains(what));
        let writes = client.apple.writes();
        let sent = |what: &str| writes.iter().any(|w| w.starts_with(what));
        let about = format!("{noes:b} {:?} {writes:?}", told.asked);
        let all = noes & ((1 << count) - 1) == 0;
        assert!(all || writes.is_empty(), "{about}");
        assert!(!sent("PATCH /v1/builds/") || said("Tell Apple"), "{about}");
        assert!(!sent("POST /v1/betaGroups/") || said("Give "), "{about}");
        assert!(!sent("DELETE ") || said("2 pictures"), "{about}");
        assert!(description(&client.apple.fake()) == "Someone's own." || said("Replace 1 text"), "{about}");
    }
}

/// The brief has these very words, in another language. In this one they are somebody's own all the same.
#[test]
fn the_same_words_in_another_language_are_no_excuse() {
    let words = "The same words in both.";
    let desk = quiet().with("Notizen bewahrt, was du schreibst. Schöne Grüße!", words);
    let fake = filled(&desk);
    describe(&fake, words);
    let told = Client::new(fake).run(&desk, "fill", &mut no).ends(4, "Nothing was sent");
    assert!(told.asked[0].contains("Replace 1 text or setting: description (en-US)."), "{:?}", told.asked);
}

/// A file in the folder's place, a link to nowhere or to elsewhere, and a folder that can't be written or that others
/// can read.
#[test]
fn what_cant_be_kept_stays() {
    for how in ["file", "nowhere", "elsewhere", "closed", "open"] {
        let desk = quiet();
        let fake = filled(&desk);
        describe(&fake, "Someone's own.");
        let mut client = Client::new(fake);
        let folder = client.keeps.clone();
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        fs::set_permissions(folder.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
        let may = |mode| {
            fs::create_dir(&folder).unwrap();
            fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        };
        match how {
            "file" => fs::write(&folder, "").unwrap(),
            "nowhere" => symlink("/nowhere/at/all", &folder).unwrap(),
            "elsewhere" => {
                // The person's alone, so that only the link is wrong with it.
                fs::set_permissions(&desk.dir, fs::Permissions::from_mode(0o700)).unwrap();
                symlink(&desk.dir, &folder).unwrap();
            }
            "closed" => may(0o500),
            _ => may(0o755),
        }
        // A test that runs as root can write anywhere.
        let root = how == "closed" && fs::write(folder.join("try"), "").is_ok();
        client.run(&desk, "fill", &mut yes);
        assert!(root || client.apple.writes().is_empty(), "{how}");
        assert!(root || description(&client.apple.fake()) == "Someone's own.", "{how}");
    }
}

/// The file it makes is the person's alone, and holds neither the key nor a password nor a token.
#[test]
fn the_kept_file_is_closed_and_without_the_key() {
    let desk = quiet();
    let fake = filled(&desk);
    set(&fake, "appStoreReviewDetails", "demoAccountPassword", &json!("their-own-password"));
    let mut client = Client::new(fake);
    client.run(&desk, "fill", &mut yes);
    assert_eq!(fs::metadata(&client.keeps).unwrap().permissions().mode() & 0o777, 0o700);
    let file = fs::read_dir(&client.keeps).unwrap().next().unwrap().unwrap().path();
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains("review demo password"), "{text}");
    let line = key().lines().nth(1).unwrap().to_owned();
    for secret in [line.as_str(), PASSWORD, "their-own-password", "eyJ"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

/// A hole at d4e04da, closed at c896a49.
#[test]
fn a_text_the_person_typed_isnt_overwritten_unasked() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, "An evening's work, typed on the website and kept nowhere else.");
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut no);
    let now = description(&client.apple.fake());
    assert!(now.starts_with("An evening's work"), "asked {:?}, and now: {now}", told.asked);
}

/// "They are kept, so that they can be put back."
#[test]
fn what_is_kept_in_nothing_isnt_replaced() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, "Someone's own.");
    let mut client = Client::new(fake);
    fs::create_dir_all(client.keeps.parent().unwrap()).unwrap();
    symlink("/dev/null", &client.keeps).unwrap();
    let told = client.run(&desk, "fill", &mut yes);
    let now = description(&client.apple.fake());
    assert!(now == "Someone's own.", "{:?}, and it is gone\n{}", told.asked, told.said);
}
