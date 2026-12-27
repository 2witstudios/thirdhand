//! What an agent writes: steps, and the names of keys.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use engine::step::{Verb, parse};
use hands::Chord;
use serde_json::{Value, json};

#[test]
fn a_mistake_anywhere_stops_the_list() {
    let good = json!({"do": "click", "target": "Save"});
    for (bad, why) in [
        (json!({"do": "clik", "target": "Save"}), "step 2: `do` can't be \"clik\""),
        (json!({"target": "Save"}), "needs `do`"),
        (json!({"do": "click"}), "`click` needs `target`"),
        (json!({"do": "type", "target": "Name"}), "`type` needs `text`"),
        (json!({"do": "type", "target": "Name", "txt": "a"}), "there is no `txt`"),
        (json!({"do": "type", "target": "Name", "text": 5}), "`text` has to be text"),
        (json!({"do": "press", "target": "cmd+save"}), "isn't a key"),
        (json!({"do": "menu", "target": "File >"}), "File > Save"),
        (json!({"do": "click", "target": "a", "risky": "yes"}), "true or false"),
        (json!("click"), "not an object"),
    ] {
        let said = parse(&json!([good, bad])).unwrap_err();
        assert!(said.contains(why) && said.ends_with("Nothing was done."), "{said}");
    }
    assert!(parse(&json!([])).is_err() && parse(&json!(null)).is_err());
}

#[test]
fn waits_have_limits() {
    let wait =
        |s: Value| parse(&json!([{"do": "wait", "target": "a", "seconds": s}])).unwrap()[0].verb.clone();
    assert_eq!(wait(json!(null)), Verb::Wait(Duration::from_secs(5)));
    assert_eq!(wait(json!(1e9)), Verb::Wait(Duration::from_secs(60)));
    assert_eq!(wait(json!(-1)), Verb::Wait(Duration::ZERO));
}

#[test]
fn chords() {
    let read = |s: &str| Chord::parse(s).map(|c| c.to_string());
    for (written, meant) in [
        ("Cmd+Shift+S", "cmd+shift+s"),
        ("enter", "return"),
        ("option+F5", "alt+f5"),
        ("cmd++", "cmd++"),
        ("+", "+"),
    ] {
        assert_eq!(read(written).as_deref(), Ok(meant));
    }
    for bad in ["", "hyper+s", "cmd+save", "f40"] {
        assert!(read(bad).is_err(), "{bad}");
    }
}
