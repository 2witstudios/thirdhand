//! `app-store mcp`: nothing that needs the person's yes happens without it, and with it only what they were asked.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;

use asc::api::store::OURS;
use asc::api::{Fake, key};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, apple, kept, png};
use crate::client::{Client, answer, nobody, yes};
use crate::racing::type_something;
use crate::resubmitting::sent_back;
use crate::secrets::clean;
use crate::submitting::{once, post, ready, submission};
use crate::{selling, uploading};

/// Each command that needs a yes, on an account where it has something to do.
fn all() -> Vec<(&'static str, Desk, Fake)> {
    let desk = Desk::new();
    let (fake, _) = ready(&desk);
    let again = Desk::new();
    let (rejected, _) = sent_back(&again, &json!({}));
    rejected.submitted.borrow_mut().clear();
    vec![
        ("submit", desk, fake),
        ("submit", again, rejected),
        ("store", selling::other(), apple()),
        ("upload", uploading::built(), Fake::new()),
        ("fill", Desk::new(), apple()),
    ]
}

#[test]
fn with_the_persons_yes_it_is_done_once_and_then_not_asked_again() {
    for (command, desk, fake) in all() {
        fake.log.borrow_mut().clear();
        let mut client = Client::new(fake);
        let told = client.run(&desk, command, &mut yes).ends(0, "");
        assert!(!told.asked.is_empty(), "{command}");
        for question in &told.asked {
            assert!(question.contains("com.example.notes"), "{question}");
            assert!(question.contains("\"Notes\" (com.example.notes)"), "as Apple names it: {question}");
            assert!(command == "store" || question.contains("1.1"), "{question}");
        }
        if command == "submit" {
            once(&client.apple.fake(), command);
        }
        let writes = client.apple.fake().writes().len();
        client.run(&desk, command, &mut nobody).ends(0, "");
        assert_eq!(client.apple.fake().writes().len(), writes);
    }
}

/// Everything that isn't the person's yes to this once is a no, and an agent can't get around one.
#[test]
fn without_their_yes_nothing_of_it_is_sent() {
    let person = json!({"dev.purepoint/answered-by": "person"});
    let answers = [
        (answer("decline", &Value::Null, &person), "asked and didn't allow it"),
        (
            answer("cancel", &Value::Null, &json!({"dev.purepoint/unanswered": "timeout"})),
            "didn't answer, which counts as a no",
        ),
        (answer("cancel", &Value::Null, &json!({"dev.purepoint/unanswered": "nobody"})), "couldn't be asked"),
        (answer("accept", &json!({"allow": "once"}), &json!({})), "couldn't be asked"),
        (answer("accept", &json!({"allow": "job"}), &person), "couldn't be asked"),
        (answer("accept", &json!({"allow": "always"}), &person), "couldn't be asked"),
    ];
    for (no, says) in &answers {
        for (command, desk, fake) in all() {
            fake.log.borrow_mut().clear();
            let mut client = Client::new(fake);
            let told = client.run(&desk, command, &mut |_| no.clone()).ends(4, says);
            assert_eq!(told.asked.len(), 1, "the first no ends it");
            assert_eq!(client.apple.fake().writes(), Vec::<String>::new(), "{command} {no}");
            // One yes isn't all of them.
            let mut count = 0;
            let told = client.run(&desk, command, &mut |q| {
                count += 1;
                if count == 1 { yes(q) } else { no.clone() }
            });
            if told.asked.len() > 1 {
                told.ends(4, says);
                assert_eq!(client.apple.fake().writes(), Vec::<String>::new(), "{command} {no}");
            }
        }
    }
}

#[test]
fn where_nobody_can_be_asked_the_person_does_it_themselves() {
    for (command, desk, fake) in all() {
        fake.log.borrow_mut().clear();
        let mut client = Client::new(fake);
        client.asks = false;
        let own = format!("app-store {command} {}", desk.dir.join("brief.toml").display());
        client.run(&desk, command, &mut nobody).ends(4, &own);
        assert_eq!(client.apple.fake().writes(), Vec::<String>::new(), "{command}");
        // Looking needs nobody.
        client.run(&desk, "status", &mut nobody);
    }
}

/// What the person said yes to was something else by then.
#[test]
fn what_changes_while_the_person_thinks_isnt_covered() {
    let desk = Desk::new();
    let (fake, _) = ready(&desk);
    fake.log.borrow_mut().clear();
    let mut client = Client::new(fake);
    let apple_ = client.apple.clone();
    let mut typed = |q: &str| {
        type_something(&apple_.fake());
        yes(q)
    };
    client.run(&desk, "submit", &mut typed).ends(1, "Someone typed this.");
    assert!(client.apple.fake().submitted.borrow().is_empty());

    let desk = selling::other();
    let mut client = Client::new(apple());
    let apple_ = client.apple.clone();
    let mut sold = |q: &str| {
        for t in apple_.fake().store.borrow_mut().things.iter_mut().filter(|t| t.kind == "apps") {
            t.attributes.insert("contentRightsDeclaration".to_owned(), Value::Null);
        }
        yes(q)
    };
    client.run(&desk, "store", &mut sold).ends(2, "this meanwhile: content rights");
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());

    // What is sent was put aside before the question.
    let desk = uploading::built();
    let mut client = Client::new(Fake::new());
    let mut built = |q: &str| {
        uploading::package(&desk, "built again meanwhile");
        yes(q)
    };
    let told = client.run(&desk, "upload", &mut built).ends(0, "It was uploaded now");
    let mark = told.asked[0].split("fingerprint ").nth(1).unwrap().split('.').next().unwrap();
    let fake = client.apple.fake();
    let store = fake.store.borrow();
    assert!(store.all("buildUploadFiles").any(|f| f.text("fileName").contains(mark)), "{:?}", told.asked);
}

/// Apple's side changes while they think: that the store has the app, what is said of the build, that it is there.
#[test]
fn what_changes_at_apple_while_the_person_thinks_is_looked_at_again() {
    let set = |fake: &Fake, kind: &str, name: &str, value: Value| {
        for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == kind && t.app == OURS) {
            t.attributes.insert(name.to_owned(), value.clone());
        }
    };
    let fake = apple();
    set(&fake, "appStoreVersions", "appVersionState", json!("PREPARE_FOR_SUBMISSION"));
    let mut client = Client::new(fake);
    let apple_ = client.apple.clone();
    let mut released = |q: &str| {
        assert!(q.ends_with("It isn't on the App Store yet."), "{q}");
        set(&apple_.fake(), "appStoreVersions", "appVersionState", json!("READY_FOR_DISTRIBUTION"));
        yes(q)
    };
    let says = "on the App Store changed while the person was asked";
    client.run(&selling::other(), "store", &mut released).ends(1, says);
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());

    let mut client = Client::new(apple());
    let apple_ = client.apple.clone();
    let mut said = |q: &str| {
        set(&apple_.fake(), "builds", "usesNonExemptEncryption", json!(true));
        yes(q)
    };
    client.run(&Desk::new(), "fill", &mut said).ends(2, "Which is true?");
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());

    let desk = uploading::built();
    let mut client = Client::new(Fake::new());
    let apple_ = client.apple.clone();
    let mut uploaded = |q: &str| {
        desk.run("upload", &apple_.fake()).ends(0, "It was uploaded now");
        yes(q)
    };
    client.run(&desk, "upload", &mut uploaded).ends(0, "It was there already");
}

/// A person who submits it themselves while the question is open has it submitted once.
#[test]
fn submitted_by_the_person_while_they_were_asked() {
    let desk = Desk::new();
    let (fake, _) = ready(&desk);
    let mut client = Client::new(fake);
    let apple_ = client.apple.clone();
    let mut website = |q: &str| {
        let site = Site::new(std::mem::replace(&mut *apple_.fake(), Fake::new()), None);
        post(&site, "/do/add-for-review", &json!({"version": crate::racing::version(&site.apple).id}));
        post(&site, "/do/submit", &submission(&site));
        *apple_.fake() = site.apple;
        yes(q)
    };
    client.run(&desk, "submit", &mut website).ends(0, "Submitted: ");
    once(&client.apple.fake(), "");
}

#[test]
fn pictures_are_taken_out_only_with_a_yes_for_as_many() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    fake.log.borrow_mut().clear();
    fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"three.png\"]");
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut |_| answer("decline", &Value::Null, &Value::Null));
    assert_eq!(
        told.asked,
        [
            "Fill in \"Notes\" (com.example.notes) 1.1 for IOS? Replace 2 pictures. What goes is kept on this computer \
          first. Add 1 picture."
        ]
    );
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
    let told = client.run(&desk, "fill", &mut yes).ends(0, "read back");
    assert_eq!(told.asked.len(), 1);
    // Which ones they were, so that they can be put back.
    let kept = kept(&client.keeps.0);
    assert!(kept.len() == 1 && kept[0]["was"].to_string().contains("one.png (app"), "{kept:?}");
}

/// It doesn't shorten a question and doesn't ask ten. Nothing is asked then, and nothing done.
#[test]
fn too_much_to_ask_is_left_to_the_person() {
    let group = |name: &str| {
        let fake = apple();
        for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "betaGroups") {
            t.attributes.insert("name".to_owned(), json!(name));
        }
        fake
    };
    let long = "x".repeat(260);
    let mut client = Client::new(group(&long));
    let desk = Desk::new().with("Friends", &long);
    let told = client.run(&desk, "fill", &mut nobody).ends(4, "doesn't fit into a question");
    assert!(told.said.contains("app-store fill "), "{}", told.said);
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());

    // Each in a part of its own.
    let fake = apple();
    let names: Vec<String> = (0..6).map(|n| format!("{n}{}", "x".repeat(140))).collect();
    for name in &names {
        let about = json!({ "name": name, "isInternalGroup": false, "hasAccessToAllBuilds": false });
        let app = json!({ "app": asc::api::store::to("apps", OURS) });
        fake.store.borrow_mut().add(OURS, "betaGroups", about, app);
    }
    let desk = Desk::new().with("[\"Friends\"]", &json!(names).to_string());
    let mut client = Client::new(fake);
    client.run(&desk, "fill", &mut nobody).ends(4, "needs more than 5 answers");
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
}

#[test]
fn one_at_a_time_and_nothing_after_a_cancel() {
    let desk = Desk::new();
    let (fake, _) = ready(&desk);
    fake.log.borrow_mut().clear();
    let mut client = Client::new(fake);
    let call = |command: &str, tool: &str| json!({"name": tool, "arguments": {"command": command, "brief": desk.dir.join("brief.toml")}});
    client.send(1, &call("submit", "run"));
    let asked = client.hear();
    assert_eq!(asked["resultType"], "input_required");
    client.send(2, &call("fill", "run"));
    let busy = client.hear();
    assert!(
        busy["content"][0]["text"].as_str().unwrap().contains("Another command is still running"),
        "{busy}"
    );
    client.send(3, &call("compare", "look"));
    assert_eq!(client.hear()["isError"], false);
    // The agent's program ends, and with it the question.
    let Client { apple, to, mut from, .. } = client;
    drop(to);
    assert_eq!(from.read_line(&mut String::new()).unwrap(), 0);
    assert_eq!(apple.fake().writes(), Vec::<String>::new());
}

/// Whoever wanted it is gone in the middle: nothing more is sent, not even the rest of what was begun.
#[test]
fn nothing_is_sent_for_a_client_that_is_gone() {
    let desk = Desk::new();
    let call = json!({"name": "run", "arguments": {"command": "fill", "brief": desk.dir.join("brief.toml")}});
    for at in [3, 40] {
        let apple = Client::new(apple()).gone_after(at, &call);
        // The request on its way still arrives.
        assert_eq!(apple.fake().log.borrow().len(), at + 1);
        assert!(at < 40 || !apple.fake().writes().is_empty(), "it hadn't begun to write");
    }
}

/// Signing in the cloud uses the key and can change the account.
#[cfg(unix)]
#[test]
fn a_build_signed_in_the_cloud_is_asked_about_first() {
    let desk = crate::building::desk("cloud");
    let mut client = Client::new(apple());
    let told = client.run(&desk, "build", &mut |_| answer("decline", &Value::Null, &Value::Null)).ends(4, "");
    assert!(
        told.asked[0].starts_with("Build com.example.notes 1.1 build 57 with Xcode and your App Store key?"),
        "{:?}",
        told.asked
    );
    assert!(!desk.dir.join("made").exists());
}

/// The program itself: the key comes over the pipe or not at all.
#[test]
fn the_key_comes_over_a_pipe_and_never_as_a_variable() {
    let desk = Desk::new();
    let start = |pipe: Option<&str>| {
        let file = desk.dir.join("pipe");
        let from = pipe.map_or("3<&-".to_owned(), |text| {
            fs::write(&file, text).unwrap();
            format!("3<'{}'", file.display())
        });
        let mut run = crate::made_up::command("/bin/sh", &desk.dir);
        run.args(["-c", &format!("exec '{}' mcp {from}", env!("CARGO_BIN_EXE_app-store"))]);
        run.env("ASC_KEY", key()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut run = run.spawn().unwrap();
        let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "look", "arguments": {"command": "status", "brief": desk.dir.join("brief.toml")},
            "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}, "io.modelcontextprotocol/clientInfo": {"name": "tests"}}}});
        // It may have ended already. If not, it answers only while someone is there.
        let mut to = run.stdin.take().unwrap();
        let _ = writeln!(to, "{ask}");
        let mut line = String::new();
        BufReader::new(run.stdout.take().unwrap()).read_line(&mut line).unwrap();
        drop(to);
        let out = run.wait_with_output().unwrap();
        let said = line + &String::from_utf8(out.stderr).unwrap();
        clean(&crate::bench::Ran { code: 0, said: said.clone() });
        (out.status.code().unwrap(), said)
    };
    let (code, said) = start(None);
    assert!(code == 4 && said.contains("over a pipe"), "{said}");
    let (code, said) = start(Some(&key()));
    assert!(code == 4 && said.contains("isn't a JSON object"), "{said}");
    // The variable is there, and isn't taken.
    let (code, said) = start(Some("{}"));
    assert!(code == 0 && said.contains("the secret ASC_KEY didn't come over the pipe"), "{said}");
}
