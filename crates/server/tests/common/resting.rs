//! A client whose questions rest, and what it gives back.

use std::time::Duration;

use serde_json::{Value, json};

use super::asking::{arguments, says};
use super::{Client, Desk, LONG};

pub const REFUSED: &str = "dev.thirdhand/refused";

/// One whose questions rest, for an agent of this name.
pub fn keeps(desk: &Desk, agent: &str) -> Client {
    let mut c = desk.friend();
    c.can["extensions"]["dev.purepoint/resting-question"] = json!({});
    let mut caller = c.caller.take().unwrap();
    caller["agent"] = json!(agent);
    caller["machine"] = json!("studio");
    c.caller = Some(caller);
    c
}

/// A question as it was sent.
#[derive(Clone, Debug)]
pub struct Sent {
    pub state: Value,
    pub meta: Value,
    pub message: String,
    pub offers: Value,
    /// The request it came back to.
    pub to: Value,
}

impl Sent {
    #[track_caller]
    pub fn of(answer: &Value) -> Sent {
        let result = &answer["result"];
        assert_eq!(result["resultType"], "input_required", "{answer}");
        let params = &result["inputRequests"]["allow"]["params"];
        Sent {
            state: result["requestState"].clone(),
            meta: params["_meta"].clone(),
            message: params["message"].as_str().unwrap().to_owned(),
            offers: params["requestedSchema"]["properties"]["allow"]["enum"].clone(),
            to: answer["id"].clone(),
        }
    }

    /// The `id` of one that is open.
    #[track_caller]
    pub fn open(&self) -> &str {
        assert!(self.meta["dev.thirdhand/rests"].is_null(), "{self:?}");
        self.meta["dev.thirdhand/id"].as_str().unwrap()
    }

    /// The `id` of one that rests, for this reason.
    #[track_caller]
    pub fn rests(&self, why: &str) -> &str {
        let rests = &self.meta["dev.thirdhand/rests"];
        assert_eq!(
            (&rests["why"], &*self.message, &self.offers),
            (&json!(why), "", &Value::Null),
            "{self:?}"
        );
        rests["id"].as_str().unwrap()
    }
}

pub fn again(id: &str) -> Value {
    json!({"allow": {"action": "cancel", "_meta": {"dev.thirdhand/again": id}}})
}

pub fn ended(id: &str) -> Value {
    json!({"allow": {"action": "cancel", "_meta": {"dev.thirdhand/ended": id}}})
}

pub fn act(steps: &Value) -> Value {
    json!({"name": "act", "arguments": {"app": "Form", "steps": steps}})
}

/// Goes on with this call.
pub fn goes(c: &mut Client, call: &Value, state: &Value, given: Value) -> Value {
    let mut call = call.clone();
    call["requestState"] = state.clone();
    call["inputResponses"] = given;
    c.ask("tools/call", call)
}

/// Asks for something risky, and has the question rest.
pub fn asleep(c: &mut Client) -> Sent {
    let call = json!({"name": "act", "arguments": arguments()});
    let asked = Sent::of(&c.ask("tools/call", call.clone()));
    let rests = Sent::of(&goes(c, &call, &asked.state, says("timeout")));
    assert!(rests.rests("time") != asked.open() && rests.state != asked.state);
    rests
}

/// The next thing that is no answer.
pub fn news(c: &mut Client) -> Value {
    let news = c.any(LONG).unwrap();
    assert_eq!(news["method"], "notifications/dev.thirdhand/ended", "{news}");
    assert!(news.get("id").is_none());
    news["params"].clone()
}

pub fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
