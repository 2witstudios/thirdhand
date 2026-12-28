//! What may go to a window in which the agent has used nothing yet: only where it was shown last, and only if the person hasn't
//! been there since. Ctrl+N opens a window, so everybody can see whether it went.

use engine::claims::{DRAFT, ELSEWHERE, THEIRS};

use crate::scene::*;

fn look(s: &Scene) {
    let seen = s.engine.look(&s.call, Some("Contract"), None, None).text;
    assert!(seen.contains("Contract"), "{seen}");
}

fn refused(out: &str) {
    pause(300);
    assert!(window("New").is_none(), "it went: {out}");
    assert!([THEIRS, ELSEWHERE, DRAFT].iter().any(|no| out.contains(no)), "{out}");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn it_goes_to_the_window_the_agent_was_shown() {
    let s = scene("first");
    // The person was there, but before the agent looked.
    s.they_click("Contract", FIELD);
    s.they_leave();
    pause(2200);
    look(&s);
    // The arrow keys and those for text wait for a use.
    for key in ["down", "backspace"] {
        refused(&s.key(key));
    }
    let out = s.key("ctrl+n");
    pause(300);
    assert!(window("New").is_some(), "it didn't go: {out}");
    assert_eq!((text("Contract").as_str(), text("Theirs").as_str()), ("", "their words"), "{out}");
    // It was no use of a window: neither that one nor the new one is the agent's now.
    let out = s.key("backspace");
    assert!([THEIRS, ELSEWHERE, DRAFT].iter().any(|no| out.contains(no)), "{out}");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn not_once_the_person_was_there_since() {
    let s = scene("since");
    look(&s);
    s.they_click("Contract", FIELD);
    s.they_leave();
    refused(&s.key("ctrl+n"));
}

/// The app shows its other window by itself, and nobody has used either.
#[test]
#[ignore = "opens windows and takes the front"]
fn not_into_another_window_than_the_one_shown() {
    let s = scene("other");
    s.they_click("Contract", FIELD);
    pause(2200);
    look(&s);
    s.comes("Theirs");
    refused(&s.key("ctrl+n"));
}
