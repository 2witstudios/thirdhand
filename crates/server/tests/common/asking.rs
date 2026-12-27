//! Asking for something risky, and what the person can say to it.

use std::time::Duration;

use hands::fake::apps;
use serde_json::{Value, json};

use super::{Client, Desk};

pub const NO: &str = "The person was asked and didn't allow it";
pub const NOTHING: &str = "The person was asked and didn't answer";
pub const NOBODY: &str = "The person couldn't be asked";
/// Only a no by the person is told as one.
pub const REFUSED: &str = "didn't allow it";

pub fn form() -> Desk {
    Desk::new(vec![apps::form(1)])
}

pub fn risky() -> Value {
    json!([{"do": "click", "target": "Import", "risky": true}])
}

pub fn arguments() -> Value {
    json!({"app": "Form", "steps": risky()})
}

/// Asks for something risky, and gives the question's state.
pub fn begin(c: &mut Client) -> Value {
    let r = c.ask("tools/call", json!({"name": "act", "arguments": arguments()}));
    assert_eq!(r["result"]["resultType"], "input_required", "{r}");
    r["result"].clone()
}

pub fn back(c: &mut Client, state: &Value, responses: Value) -> Value {
    let params =
        json!({"name": "act", "arguments": arguments(), "requestState": state, "inputResponses": responses});
    c.ask("tools/call", params)
}

/// What PurePoint gives back for each thing the person can do, letter by letter.
pub fn says(what: &str) -> Value {
    json!({"allow": match what {
        "once" => json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": "person"}}),
        "no" => json!({"action": "decline", "_meta": {"dev.purepoint/answered-by": "person"}}),
        why => json!({"action": "cancel", "_meta": {"dev.purepoint/unanswered": why}}),
    }})
}

/// A host that waits less long for the person, in its window and in a chat.
pub fn hasty(window: u64, chat: u64) -> Desk {
    let mut desk = form();
    let ms = Duration::from_millis;
    let host = Desk::host(&desk.fake, &desk.person, &desk.note).waiting_at_most(ms(window), ms(chat));
    desk.host = std::sync::Arc::new(host);
    desk
}
