//! What the person is told of a step that is on no list of deeds: a question without a reason reads as harmless.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use engine::guard::Question;
use engine::risk::Risk;
use engine::rules::What;
use hands::Role;
use hands::fake::{FakeApp, w};

const ATTACHES: Option<&str> = Some("may attach a file");
const SIGNS_IN: Option<&str> = Some("may sign you in");
const AGREES: Option<&str> = Some("may agree to something");

fn asked(name: &str) -> Question {
    let all = vec![w(Role::Window, "Zorp"), w(Role::Text, "Quux"), w(Role::Button, name)];
    let mut desk = Desk::new(vec![FakeApp::new(1, "App", all)]);
    desk.caller.job = Some("job".into());
    desk.does(&[("click", name, "")]);
    let asked = desk.person.asked.lock().unwrap();
    asked.first().unwrap_or_else(|| panic!("{name} ran")).clone()
}

#[test]
fn a_name_that_speaks_of_something_says_so() {
    for (hint, names) in [
        (ATTACHES, &["Attach", "Attach file", "Datei anhängen", "添付"][..]),
        (
            SIGNS_IN,
            &["Sign in", "Log in", "Sign in with Zorp", "Mit Zorp anmelden", "Zorpでログイン", "登录"],
        ),
        (
            AGREES,
            &[
                "Accept all",
                "I agree to the terms",
                "Accept cookies",
                "Alle akzeptieren",
                "同意する",
                "모두 동의",
            ],
        ),
    ] {
        for name in names {
            let question = asked(name);
            assert_eq!((question.risk, question.hint), (Risk::Unclear, hint), "{name}");
            // It is only told. The rule is the one for whatever isn't known.
            assert_eq!(question.never.unwrap().what, Some(What::Unclear), "{name}");
        }
    }
    for name in ["Add to cart", "Zorp", "Don't accept", "不同意", "Agreement", "Create"] {
        assert_eq!(asked(name).hint, None, "{name}");
    }
}

/// Contract §6: "It is never offered for a button that signs in."
#[test]
fn signing_in_is_not_for_the_job() {
    assert!(asked("Sign in").for_job.is_none());
    assert!(asked("Zorp").for_job.is_some());
}
