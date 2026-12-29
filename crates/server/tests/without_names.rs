//! PurePoint's daemon outside the person's desktop session can't check that this is thirdhand. So it sends only what makes the rules
//! stricter, and says of nobody whose they are (HAND-ISSUE.12). They hold all the same.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::asking::form;
use common::read;
use serde_json::{Value, json};

/// Layers with no name, and no agent, computer, job or `kept`.
fn sent(machine: &Value, role: &Value) -> Value {
    json!({"layers": [
        {"who": "machine", "level": "ask", "rules": machine},
        {"who": "role", "level": "full", "rules": role}]})
}

/// How often their window asks for one press, whether it was done, and the answer. The person says yes to all.
fn press(rules: Value) -> (usize, usize, Value) {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    // Nobody vouches for it, and it says that it can put questions.
    let mut c = desk.client();
    c.can = desk.friend().can;
    c.caller = Some(rules);
    let steps = json!([{"do": "click", "target": "Import", "risky": true}]);
    let out = c.ask("tools/call", json!({"name": "act", "arguments": {"app": "Form", "steps": steps}}));
    let asked = desk.person.asked.lock().unwrap().len();
    (asked, desk.record().len(), out)
}

#[test]
fn a_never_holds_of_either_layer_also_beside_a_closer_ask() {
    let never = json!([{"id": "1", "app": "*", "answer": "never"}]);
    let ask = json!([{"id": "2", "app": "Form", "answer": "ask"}]);
    let none = json!([]);
    for (what, machine, role) in [
        ("the machine's", &never, &none),
        ("the role's", &none, &never),
        ("the machine's beside a closer ask of the role", &never, &ask),
        ("the role's beside a closer ask of the machine", &ask, &never),
    ] {
        let (asked, done, out) = press(sent(machine, role));
        assert_eq!((asked, done, read(&out).0), (0, 0, false), "{what}: {out}");
    }
    // Without a "never" it is asked about, in thirdhand's own window, and their yes there counts.
    for (machine, role) in [(&ask, &none), (&none, &ask), (&none, &none)] {
        let (asked, done, out) = press(sent(machine, role));
        assert!(asked >= 1 && done == 1 && read(&out).0, "{asked} asked, {done} done: {out}");
    }
}

/// An `id` is text. A number would refuse the whole call, as every rule does that can't be read.
#[test]
fn a_number_for_an_id_does_nothing() {
    let (asked, done, out) = press(sent(&json!([{"id": 1, "app": "Form", "answer": "ask"}]), &json!([])));
    assert_eq!((asked, done, read(&out).0), (0, 0, false), "{out}");
    assert!(read(&out).1.contains("`id` has to be text"), "{out}");
}
