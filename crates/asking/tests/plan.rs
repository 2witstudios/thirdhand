//! What a card with a whole plan may hold, to the letter of PurePoint's contract.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{BufRead, BufReader, Write, pipe};
use std::time::Duration;

use asking::{About, Chat, Done, Program, Question, plan_fits};
use serde_json::{Value, json};

fn lines(n: usize, long: usize) -> Vec<String> {
    vec!["ä".repeat(long); n]
}

#[test]
fn a_card_holds_a_hundred_lines_and_no_empty_one() {
    for (fits, plan) in [
        (true, lines(1, 1)),
        (true, lines(100, 80)),
        (true, lines(26, 300)),
        (false, vec![]),
        (false, lines(101, 1)),
        (false, lines(1, 301)),
        // Each is short enough, and all of them are 8001 characters.
        (false, [lines(99, 80), lines(1, 81)].concat()),
        (false, lines(1, 0)),
        (false, vec!["One".to_owned(), " ".to_owned()]),
    ] {
        assert_eq!(plan_fits(&plan), fits, "{} lines", plan.len());
        assert_eq!(Question::plan("Do it?", "Shop", &plan).is_some(), fits);
    }
    assert_eq!(Question::plan(&"a".repeat(301), "Shop", &lines(1, 1)), None);
    // What can't be seen is no line, and none can begin another one.
    assert_eq!(Question::plan("Do it?", "Shop", &["\u{200b}\u{202e}".to_owned()]), None);
    let sly = Question::plan("Do it?", "Shop", &["One\nTwo".to_owned()]);
    assert_eq!(sly, Question::plan("Do it?", "Shop", &["One Two".to_owned()]));
}

/// Asks with a card, and in a sentence when that can't be shown.
struct Shop;

impl Program for Shop {
    type Use = ();
    type Caller = String;

    fn about(&self) -> About {
        let (tools, extensions) = (json!([]), json!({}));
        About { name: "shop", title: "Shop", version: "0", instructions: "", tools, extensions }
    }

    fn read(&self, _: &str, _: &Value) -> Option<Result<(), String>> {
        Some(Ok(()))
    }

    fn caller(&self, _: &str, given: Option<&Value>) -> Result<String, String> {
        given.and_then(Value::as_str).map(str::to_owned).ok_or_else(|| "Nobody may.".to_owned())
    }

    fn run(&self, (): &(), caller: String, chat: &Chat<'_, String>) -> Done {
        let wait = Duration::from_secs(5);
        let card = Question::plan("Do it?", "Shop", &lines(2, 9)).unwrap();
        let answer = chat.ask_plan(&card, wait, &|| false);
        let answer =
            answer.unwrap_or_else(|| chat.ask(&Question::new("Do it?", "Shop").unwrap(), wait, &|| false));
        let caller = chat.newest().unwrap_or(caller);
        Done { text: format!("{caller}: {answer:?}"), ..Done::default() }
    }
}

/// Uses the tool as each of these callers in turn, and brings what they say to a question. Gives how many questions had
/// a card, how many had none, and the end.
fn used(calls: &[(Value, Value)]) -> (usize, usize, String) {
    let ((theirs, mut to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
    std::thread::spawn(move || asking::serve(&Shop, BufReader::new(theirs), out));
    let (mut from, mut token, mut cards, mut plain) = (BufReader::new(from), Value::Null, 0, 0);
    for (caller, answer) in calls {
        let mut params = json!({"name": "do", "arguments": {}, "_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28", "dev.purepoint/caller": caller,
            "io.modelcontextprotocol/clientInfo": {"name": "tests"},
            "io.modelcontextprotocol/clientCapabilities": {"elicitation": {}, "extensions": {
                "dev.purepoint/person-only": {}, "dev.purepoint/person-only-plan": {}}}}});
        if !token.is_null() {
            params["requestState"] = token.take();
            params["inputResponses"] = json!({"allow": answer});
        }
        writeln!(to, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}))
            .unwrap();
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        let mut result = serde_json::from_str::<Value>(&line).unwrap()["result"].take();
        if result["resultType"] == "complete" {
            return (cards, plain, result["content"][0]["text"].as_str().unwrap().to_owned());
        }
        let mark = &result["inputRequests"]["allow"]["params"]["_meta"]["dev.purepoint/person-only"];
        if mark["plan"].is_null() {
            plain += 1
        } else {
            cards += 1
        }
        token = result["requestState"].take();
    }
    panic!("it never ended")
}

/// A card is a question like any other for whoever calls: who brings the answer counts from then on, and one who isn't
/// listened to brings none, not even that the card couldn't be shown.
#[test]
fn a_card_goes_by_who_calls() {
    let (me, nobody) = (json!("me"), json!(7));
    let yes = json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": "person"}});
    let unshown = json!({"action": "cancel", "_meta": {"dev.purepoint/unanswered": "plan"}});
    let begin = (me.clone(), Value::Null);
    assert_eq!(used(&[begin.clone(), (me.clone(), yes.clone())]), (1, 0, "me: Yes(Once)".to_owned()));
    assert_eq!(used(&[begin.clone(), (json!("later"), yes.clone())]), (1, 0, "later: Yes(Once)".to_owned()));
    let in_words = [begin.clone(), (me.clone(), unshown.clone()), (me, yes.clone())];
    assert_eq!(used(&in_words), (1, 1, "me: Yes(Once)".to_owned()));
    for answer in [yes, unshown] {
        let (cards, plain, end) = used(&[begin.clone(), (nobody.clone(), answer)]);
        assert_eq!((cards, plain), (1, 0), "{end}");
        assert_eq!(end, "Nobody may. The answer that came with it doesn't count.\n\nme: Unanswered(Nobody)");
    }
}
