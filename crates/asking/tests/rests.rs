//! A program whose questions rest, between what it does itself.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{BufRead, BufReader, PipeWriter, Write, pipe};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use asking::{About, Answer, Chat, Done, Program, Question, Rested, Resting, Why};
use serde_json::{Value, json};

/// Takes its time before it has a question rest that had no answer.
struct Slow {
    rests: bool,
}

impl Program for Slow {
    type Use = ();
    type Caller = ();

    fn about(&self) -> About {
        let (name, extensions) = ("slow", json!({}));
        About { name, title: "Slow", version: "1", instructions: "", tools: json!([]), extensions }
    }

    fn read(&self, _: &str, _: &Value) -> Option<Result<(), String>> {
        Some(Ok(()))
    }

    fn caller(&self, _: &str, _: Option<&Value>) -> Result<(), String> {
        Ok(())
    }

    fn rests(&self, (): &()) -> bool {
        self.rests
    }

    fn run(&self, (): &(), (): (), chat: &Chat<'_, ()>) -> Done {
        let question = Question::new("Now?", "").unwrap();
        let answer = chat.ask(&question, Duration::from_millis(100), &|| false);
        assert_eq!(answer, Answer::Unanswered(Why::Timeout));
        std::thread::sleep(Duration::from_millis(400));
        let rested = chat.can_rest().then(|| chat.rest(Resting::Time, &|| false, &|| false));
        assert!(!matches!(rested, Some(Rested::Over(Answer::Yes(_)))), "{rested:?}");
        Done { text: format!("{rested:?}"), ..Done::default() }
    }
}

fn client(rests: bool) -> (PipeWriter, Receiver<Value>, std::thread::JoinHandle<()>) {
    let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
    let serves = std::thread::spawn(move || asking::serve(&Slow { rests }, BufReader::new(theirs), out));
    let (tell, heard) = channel();
    std::thread::spawn(move || {
        BufReader::new(from).lines().all(|l| tell.send(serde_json::from_str(&l.unwrap()).unwrap()).is_ok())
    });
    (to, heard, serves)
}

fn call(to: &mut PipeWriter, id: u64, more: &Value) {
    let can = json!({"elicitation": {}, "extensions": {"dev.purepoint/person-only": {}, "dev.purepoint/resting-question": {}}});
    let mut params = json!({"name": "x", "arguments": {}, "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": can}});
    params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    writeln!(to, "{}", json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params}))
        .unwrap();
}

const LONG: Duration = Duration::from_secs(10);

fn allow(result: &Value) -> &Value {
    &result["result"]["inputRequests"]["allow"]["params"]["_meta"]
}

/// Its time was up, though the program hasn't said so yet.
#[test]
fn a_yes_between_the_time_and_the_rest_is_too_late() {
    let (mut to, heard, _) = client(true);
    call(&mut to, 1, &json!({}));
    let asked = heard.recv_timeout(LONG).unwrap();
    std::thread::sleep(Duration::from_millis(250));
    let yes = json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": "person"}});
    let state = asked["result"]["requestState"].clone();
    call(&mut to, 2, &json!({"requestState": state, "inputResponses": {"allow": yes}}));
    let rests = heard.recv_timeout(LONG).unwrap();
    assert_eq!((&rests["id"], &allow(&rests)["dev.thirdhand/rests"]["why"]), (&json!(2), &json!("time")));
    let id = allow(&rests)["dev.thirdhand/rests"]["id"].clone();
    let opens = json!({"action": "cancel", "_meta": {"dev.thirdhand/again": id}});
    let state = rests["result"]["requestState"].clone();
    call(&mut to, 3, &json!({"requestState": state, "inputResponses": {"allow": opens}}));
    let done = heard.recv_timeout(LONG).unwrap();
    assert_eq!(done["result"]["content"][0]["text"], "Some(Opened)", "{done}");
}

/// However little the program looks at that itself.
#[test]
fn a_cancelled_one_ends_and_nobody_is_told() {
    let (mut to, heard, serves) = client(true);
    call(&mut to, 1, &json!({}));
    heard.recv_timeout(LONG).unwrap();
    assert_eq!(heard.recv_timeout(LONG).unwrap()["params"]["how"], "rests");
    let gone = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 1}});
    writeln!(to, "{gone}").unwrap();
    assert!(heard.recv_timeout(Duration::from_millis(700)).is_err());
    // Nor does the end of the client wait for it.
    call(&mut to, 2, &json!({}));
    drop(to);
    serves.join().unwrap();
}

#[test]
fn where_none_rests_none_has_an_id() {
    let (mut to, heard, _) = client(false);
    call(&mut to, 1, &json!({}));
    let asked = heard.recv_timeout(LONG).unwrap();
    assert!(allow(&asked)["dev.purepoint/person-only"].is_object());
    assert!(allow(&asked)["dev.thirdhand/id"].is_null(), "{asked}");
}
