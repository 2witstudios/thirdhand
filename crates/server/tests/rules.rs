//! The rules that come with a call: from whom they are taken, what a question offers, and what goes back.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::asking::{NO, form, says};
use common::{Client, has, read};
use hands::fake::{FakeApp, Opens, apps, w};
use hands::{Kind, Place, Role};
use serde_json::{Value, json};

const USED: &str = "dev.purepoint/used";

/// An agent with one layer, as PurePoint says it.
fn agent(level: &str, rules: &Value, kept: &Value) -> Value {
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": kept,
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": rules}]})
}

fn import() -> Value {
    json!({"name": "act", "arguments": {"app": "Form", "steps": [{"do": "click", "target": "Import"}]}})
}

/// Gives this word to the question that is open.
fn answer(c: &mut Client, asked: &Value, word: &str) -> Value {
    let mut again = import();
    again["requestState"] = asked["requestState"].clone();
    again["inputResponses"] = says("once");
    again["inputResponses"]["allow"]["content"]["allow"] = json!(word);
    c.ask("tools/call", again)
}

fn asked(result: &Value) -> (&Value, &Value, &Value) {
    assert_eq!(result["resultType"], "input_required", "{result}");
    let params = &result["inputRequests"]["allow"]["params"];
    let words = &params["requestedSchema"]["properties"]["allow"]["enum"];
    (&params["message"], words, &params["_meta"]["dev.purepoint/person-only"]["rule"])
}

#[test]
fn an_always_makes_a_rule_that_lets_the_next_call_through() {
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("ask", &json!([]), &json!([])));
    // First for being in the app, which the chat puts in its own words.
    let first = c.ask("tools/call", import())["result"].clone();
    let (message, words, place) = asked(&first);
    let id = place["app"].clone();
    assert_eq!((message, words), (&json!(""), &json!(["once", "job", "always"])));
    assert_eq!(*place, json!({"app": id, "app_name": "Form"}));
    // Then for the step, with all that stands around the button.
    let second = answer(&mut c, &first, "always")["result"].clone();
    let (message, words, button) = asked(&second);
    has(message.as_str().unwrap(), "“Import…”");
    has(
        message.as_str().unwrap(),
        ". A yes for this job is one to this button also with other things filled in.",
    );
    assert_eq!(*words, json!(["once", "job", "always"]));
    assert_eq!((&button["what"], &button["control"]), (&json!("unclear"), &json!("Import…")));
    has(button["exactly"].as_str().unwrap(), "Newsletter");
    assert!(desk.record().is_empty());
    let done = answer(&mut c, &second, "always");
    assert!(read(&done).0, "{done}");
    // The client keeps both and sends them along.
    let keep = |rule: &Value, id: &str| {
        let mut rule = rule.clone();
        rule.as_object_mut().unwrap().remove("app_name");
        (rule["id"], rule["answer"]) = (json!(id), json!("allow"));
        rule
    };
    let mut kept = json!([keep(place, "cr-place"), keep(button, "cr-button")]);
    kept[1]["times"] = json!(1);
    let mut next = desk.friend();
    next.caller = Some(agent("ask", &json!([]), &kept));
    let out = next.ask("tools/call", import());
    assert!(read(&out).0, "{out}");
    assert_eq!(out["result"]["_meta"][USED]["cr-button"], 1);
    assert_eq!(desk.record().len(), 2);
    assert!(desk.person.asked.lock().unwrap().is_empty());
}

#[test]
fn a_never_that_comes_along_holds_and_goes_back_by_name() {
    let desk = form();
    let mut c = desk.friend();
    let never = json!([{"id": "cr-no", "answer": "never", "what": "unclear"}]);
    c.caller = Some(agent("full", &never, &json!([])));
    let out = c.ask("tools/call", import());
    assert!(!read(&out).0 && desk.record().is_empty(), "{out}");
    assert_eq!(out["result"]["_meta"][USED], json!({"cr-no": 1}));
}

/// This computer has a say as well: what comes along never makes it less strict.
#[test]
fn this_computers_own_level_counts_too() {
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("full", &json!([]), &json!([])));
    asked(&c.ask("tools/call", import())["result"]);
}

#[test]
fn rules_that_cannot_be_read_refuse_the_call() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    for bad in [
        json!(null),
        json!({}),
        agent("off", &json!([]), &json!([])),
        agent("full", &json!([{"id": "a", "answer": "never", "whit": "send"}]), &json!([])),
    ] {
        let mut c = desk.friend();
        c.caller = Some(bad);
        let (ok, text) = read(&c.ask("tools/call", import()));
        assert!(!ok);
        has(&text, "The rules for this agent can't be read, so nothing is done.");
    }
    assert!(desk.record().is_empty());
}

/// Any program can write rules for itself. What they allow counts only from one that speaks for the person.
#[test]
fn an_agent_gives_itself_no_rules() {
    let desk = form();
    let all = json!([{"id": "me", "answer": "allow", "what": "unclear", "app": "*"}]);
    let mut c = desk.client();
    c.can = desk.friend().can;
    c.caller = Some(agent("full", &all, &all));
    let out = c.ask("tools/call", import());
    has(&read(&out).1, NO);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
    assert_eq!(out["result"]["_meta"].get(USED), Some(&json!({})), "neither let it through");
    assert!(desk.record().is_empty());
}

/// Whoever isn't known has no job that ends and nobody who keeps their rules. Their connection is the job.
#[test]
fn for_this_job_holds_as_long_as_the_connection() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.job.store(true, Ordering::SeqCst);
    let asked = || desk.person.asked.lock().unwrap().len();
    let mut c = desk.client();
    for _ in 0..3 {
        assert!(read(&c.ask("tools/call", import())).0);
    }
    assert_eq!(asked(), 1);
    assert!(read(&desk.client().ask("tools/call", import())).0);
    assert_eq!(asked(), 2);
    // Or until the person stops everything.
    desk.host.stop();
    assert!(!read(&c.ask("tools/call", import())).0);
    let mut line = desk.connect(None);
    std::io::Write::write_all(&mut line.1, b"{\"thirdhand\":1,\"want\":\"resume\"}\n").unwrap();
    let _ = line.2.recv_timeout(common::LONG).unwrap();
    assert!(read(&c.ask("tools/call", import())).0);
    assert_eq!(asked(), 3);
}

/// Without a job of its own nobody could say when a yes for it ends.
#[test]
fn for_this_job_takes_a_job() {
    let desk = form();
    let mut c = desk.friend();
    let mut agent = agent("ask", &json!([]), &json!([]));
    agent.as_object_mut().unwrap().remove("job");
    c.caller = Some(agent);
    let first = c.ask("tools/call", import())["result"].clone();
    assert_eq!(*asked(&first).1, json!(["once", "always"]));
}

/// The chat puts a question about a place in its own words, from the rule. The field has to be there, and empty.
#[test]
fn a_new_app_or_website_is_asked_by_its_rule_alone() {
    // Its rule for this page, and what else the question offers.
    for (address, site, words) in [
        ("https://example.com/a?b", "example.com", json!(["once", "job", "always"])),
        // Anyone on the way can be this one, so it isn't for good. Never still is.
        ("http://example.com/", "example.com:80", json!(["once", "job"])),
        ("http://example.com:8080/", "example.com:8080", json!(["once", "job"])),
        ("https://example.com:8443/", "example.com:8443", json!(["once", "job"])),
        ("http://localhost:8080/", "localhost:8080", json!(["once", "job", "always"])),
    ] {
        let page = w(Role::Page, "Shop").at(address);
        let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "Shop"), page]);
        app.app.kind = Kind::Browser;
        let desk = common::Desk::new(vec![app]);
        let mut c = desk.friend();
        c.caller = Some(agent("ask", &json!([]), &json!([])));
        let look = json!({"name": "look", "arguments": {"app": "App"}});
        let first = c.ask("tools/call", look.clone())["result"].clone();
        let (message, offered, rule) = asked(&first);
        assert_eq!((message, offered), (&json!(""), &json!(["once", "job", "always"])));
        assert_eq!(rule["app_name"], "App");
        let mut again = look;
        again["requestState"] = first["requestState"].clone();
        again["inputResponses"] = says("once");
        let second = c.ask("tools/call", again)["result"].clone();
        assert_eq!(asked(&second), (&json!(""), &words, &json!({"site": site})), "{address}");
    }
}

/// An app that calls itself nothing, or more than a chat shows, has no rule there. Then the question says it all.
#[test]
fn an_app_whose_name_cannot_be_shown_is_asked_about_in_words() {
    for (name, seen) in [("Form", false), (&*"Form ".repeat(21), true)] {
        let mut form = apps::form(1);
        form.app.name = name.into();
        let desk = common::Desk::new(vec![form]);
        let mut c = desk.friend();
        c.caller = Some(agent("ask", &json!([]), &json!([])));
        let result =
            c.ask("tools/call", json!({"name": "look", "arguments": {"app": name}}))["result"].clone();
        let (message, words, rule) = asked(&result);
        assert_eq!(message.as_str().unwrap().contains("Form"), seen, "{message}");
        assert_eq!(
            (words.as_array().unwrap().len(), rule.is_null()),
            if seen { (2, true) } else { (3, false) }
        );
    }
}

/// What can't be kept can still be forbidden: by the button's name, without all that stands around it.
#[test]
fn a_rule_without_always_is_never_alone() {
    let mut form = apps::form(1);
    // A picture that couldn't be read: what stands there can't be kept.
    form.widgets.push(w(Role::Image, ""));
    let desk = common::Desk::new(vec![form]);
    let mut c = desk.friend();
    let every = json!([{"id": "apps", "app": "*", "answer": "allow"}]);
    c.caller = Some(agent("ask", &every, &json!([])));
    let result = c.ask("tools/call", import())["result"].clone();
    let (_, words, rule) = asked(&result);
    assert_eq!(*words, json!(["once", "job"]));
    let id = rule["app"].clone();
    let whole = json!({"what": "unclear", "app": id, "app_name": "Form", "control": "Import…"});
    assert_eq!(*rule, whole);
}

/// Of two keys only the last would be read, and the other could be the one that says no.
#[test]
fn the_same_key_twice_refuses_the_call() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut c = desk.friend();
    c.caller = Some(agent("full", &json!([{"id": "a", "answer": "never", "app": "*"}]), &json!([])));
    let good = c.message("tools/call", import());
    for (key, twice) in [
        (r#""answer":"never""#, r#""answer":"never","answer":"allow""#),
        (r#""answer":"never""#, r#""answer":"never","\u0061nswer":"allow""#),
        (r#""rules":["#, r#""rules":[],"rules":["#),
        (r#""dev.purepoint/caller":"#, r#""dev.purepoint/caller":{},"dev.purepoint/caller":"#),
    ] {
        let (id, line) = good.clone();
        assert!(line.contains(key), "{line}");
        c.raw(&line.replacen(key, twice, 1));
        let out = c.answer(id);
        assert_eq!(out["error"]["message"], "The same key stands in it twice", "{out}");
    }
    assert!(desk.record().is_empty());
}

/// Our own window has a third button only where the question says so, and tells of it only if it has that button.
#[test]
fn the_window_says_how_long_a_yes_holds() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut c = desk.client();
    assert!(read(&c.ask("tools/call", import())).0);
    assert!(c.act("Form", common::asking::risky()).0);
    let asked = desk.person.asked.lock().unwrap();
    let [longer, once] = [0, 1].map(|n| server::longer(&asked[n]));
    let (button, words) = longer.unwrap();
    assert_eq!(button, "Allow until it closes");
    has(words, "at most 12 hours");
    has(&server::words(&asked[0], true), words);
    let mut question = asked[0].clone();
    let asked_button =
        asked.iter().find(|q| q.for_job.as_ref().is_some_and(|r| r.control.is_some())).unwrap();
    for until_closed in [true, false] {
        question.until_closed = until_closed;
        let (button, line) = server::longer(&question).unwrap();
        let [with, without] = [true, false].map(|has| server::words(&question, has));
        assert!(with.ends_with(line), "{with}");
        assert!(!without.contains(button) && !without.contains("12 hours"), "{without}");
        // What it says of this button goes the same way.
        question.for_job = asked_button.for_job.clone();
        let [with, without] = [true, false].map(|has| server::words(&question, has));
        assert!(with.contains("A yes ") && !without.contains("A yes "), "{with}\n\n{without}");
        question.for_job = asked[0].for_job.clone();
    }
    assert_eq!(once, None);
}

/// What a click on Open comes to in a browser's window for files with this path in it, where a rule allows `upload` alone.
fn opens(path: &str) -> (common::Desk, Value) {
    let page = Place::page("https://shop.example.org/", None);
    let mut shown = w(Role::Page, "Shop");
    shown.control.place = page.clone();
    let mut field = w(Role::Combo, "File name:").holds(path);
    let (mut dialog, mut open) = (w(Role::Dialog, "Open"), w(Role::Button, "Open"));
    (dialog.control.depth, field.control.depth, open.control.depth, shown.control.depth) = (1, 2, 2, 1);
    let mut window = w(Role::Window, &"A page with a very long title ".repeat(4));
    window.control.depth = 0;
    let mut app = FakeApp::new(1, "Google Chrome", vec![window, shown, dialog, field, open]);
    app.app.kind = Kind::Browser;
    app.opens = Some(Opens {
        by: (4, 5),
        disk: vec![(path.into(), path.into())],
        page: Some(page),
        ..Opens::default()
    });
    let desk = common::Desk::new(vec![app]);
    let mut c = desk.friend();
    let every = json!([{"id": "a", "app": "*", "answer": "allow"}, {"id": "s", "site": "*", "answer": "allow"},
        {"id": "u", "what": "upload", "answer": "allow"}]);
    c.caller = Some(agent("ask", &json!([]), &every));
    let step = json!([{"do": "click", "target": "Open"}]);
    let act = json!({"name": "act", "arguments": {"app": "Google Chrome", "steps": step}});
    let result = c.ask("tools/call", act)["result"].clone();
    drop(c);
    (desk, result)
}

/// A question that doesn't fit a chat is asked at the computer, where whoever is away can't answer it.
#[test]
fn a_question_for_a_file_fits_a_chat_with_its_whole_path() {
    let long = "C:\\made-up\\made-up-name\\AppData\\Local\\Temp\\a-folder\\proof.txt";
    let (_desk, result) = opens(long);
    let (message, words, rule) = asked(&result);
    let message = message.as_str().unwrap();
    has(message, &format!("Give the website the file “{long}” on shop.example.org."));
    assert_eq!(*words, json!(["once", "always"]), "{message}");
    assert_eq!((&rule["what"], &rule["site"]), (&json!("upload"), &json!("shop.example.org")));
}

/// Our own window has no "always", so it doesn't say what one would be for.
#[test]
fn our_own_window_says_nothing_of_always() {
    let (desk, _) = opens("C:\\made-up\\taxes.pdf");
    desk.person.yes.store(true, Ordering::SeqCst);
    let step = json!([{"do": "click", "target": "Open"}]);
    desk.client().act("Google Chrome", step);
    let asked = desk.person.asked.lock().unwrap();
    let question = asked.iter().find(|q| q.what.contains("taxes.pdf")).unwrap();
    has(&question.told(true, true), "“Always” is for all files right in that folder, on this website");
    for words in [true, false].map(|has| server::words(question, has)) {
        has(&words, "ive the website the file “C:\\made-up\\taxes.pdf” on shop.example.org");
        assert!(!words.contains("“Always”"), "{words}");
    }
}

/// For a path of any length: first the words that it hands a file to a website go, which the question says already, then
/// the hint about the rule. The path, the website and what "always" is for never do: then it is asked at the computer.
#[test]
fn what_gives_way_to_a_long_path_is_never_the_path_or_the_website() {
    const HINT: &str = " The `upload` rule covers no file: that takes one for a folder and website.";
    const HANDS: &str = " It hands a file to a website.";
    let mut seen = Vec::new();
    for length in (30..320).step_by(9) {
        let path = format!("C:\\made-up\\{}\\taxes.pdf", "n".repeat(length - 21));
        assert_eq!(path.chars().count(), length);
        let (desk, result) = opens(&path);
        let says = format!("ive the website the file “{path}” on shop.example.org");
        if result["resultType"] != "input_required" {
            let at_the_computer = desk.person.asked.lock().unwrap().clone();
            let [question] = &at_the_computer[..] else { panic!("{length}: {at_the_computer:?}, {result}") };
            has(&server::words(question, true), &says);
            seen.push("the computer");
            continue;
        }
        let message = asked(&result).0.as_str().unwrap();
        has(message, &says);
        has(message, "“Always” is for all files right in that folder, on this website.");
        let (hint, hands, long) = (message.contains(HINT), message.contains(HANDS), message.chars().count());
        let without = |shown: bool, words: &str| if shown { 0 } else { words.len() };
        let with_all = long + without(hint, HINT) + without(hands, HANDS);
        assert!(hands || with_all > asking::LONGEST_QUESTION, "{length}: {message}");
        assert!(hint || !hands && long + HINT.len() > asking::LONGEST_QUESTION, "{length}: {message}");
        seen.push(match (hint, hands) {
            (true, true) => "all",
            (true, false) => "no reason",
            _ => "no hint",
        });
    }
    seen.dedup();
    assert_eq!(seen, ["all", "no reason", "no hint", "the computer"]);
}
