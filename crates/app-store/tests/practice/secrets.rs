//! The key, the tokens and the demo password never come out, whatever happens.

use app_store::wire::{Request, Sent, Wire};
use std::cell::RefCell;

use crate::bench::{Desk, FAST, PASSWORD, Ran, apple};
use app_store::{Outside, run};
use asc::api::{Fake, Fault, key};

/// Nothing of the key, no token, no password.
#[track_caller]
pub(crate) fn clean(ran: &Ran) {
    let key = key();
    let lines = key.lines().filter(|l| !l.starts_with("-----"));
    for secret in lines.chain([PASSWORD, "Bearer", "eyJ", "/signed/"]) {
        assert!(!ran.said.contains(secret), "{secret} in\n{}", ran.said);
    }
}

#[test]
fn not_in_any_ending() {
    let desk = Desk::new();
    clean(&desk.run("check", &apple()));
    clean(&desk.run("compare", &apple()));
    clean(&desk.run("fill", &apple()).ends(0, ""));
    for fault in [Fault::Status(401), Fault::Status(403), Fault::LostAfter, Fault::Agreement, Fault::NotSent]
    {
        for at in ["GET ", "POST ", "PATCH ", "PUT "] {
            let fake = apple();
            fake.fault(at, 0, 99, fault);
            clean(&desk.run("fill", &fake));
        }
    }
}

#[test]
fn a_changed_password_is_said_to_differ_and_not_shown() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    let env = |name: &str| match name {
        "ASC_KEY" => Some(key()),
        "DEMO_NAME" => Some("reviewer-1".to_owned()),
        _ => Some("another-password".to_owned()),
    };
    let ran = desk.run_with("compare", &fake, &env).ends(1, "review demo password");
    clean(&ran);
    assert!(!ran.said.contains("another-password"), "{}", ran.said);
}

#[test]
fn a_missing_or_broken_key_is_the_persons() {
    let desk = Desk::new();
    desk.run_with("compare", &apple(), &|_| None).ends(4, "the secret ASC_KEY isn't in the environment");
    let ran = desk.run_with("compare", &apple(), &|_| Some("tr0ub4dor".to_owned()));
    assert!(!ran.ends(4, "isn't the contents of").said.contains("tr0ub4dor"));
    // As a one-line variable.
    let env = |name: &str| {
        if name == "ASC_KEY" { Some(key().replace('\n', "\\n")) } else { Some("x-secret".to_owned()) }
    };
    desk.run_with("compare", &apple(), &env).ends(1, "differs version");
}

#[test]
fn a_secret_in_the_brief_is_not_quoted() {
    for (from, to) in [
        ("\"DEMO_PASSWORD\"", "\"tr0ub4dor\""),
        ("{ name = \"DEMO_NAME\", password = \"DEMO_PASSWORD\" }", "\"tr0ub4dor\""),
        ("\"ASC_KEY\"", "\"tr0ub4dor\""),
        ("\"ASC_KEY\"", "\"tr0ub4dor"),
    ] {
        let ran = Desk::new().with(from, to).run("fill", &apple()).ends(2, "Ask the person");
        assert!(!ran.said.contains("tr0ub"), "{}", ran.said);
    }
}

/// Repeats everything it was sent in its answer, as a server's error page may.
struct Echo<'a>(&'a Fake, RefCell<bool>);

impl Wire for Echo<'_> {
    fn send(&self, request: &Request) -> Sent {
        match self.0.send(request) {
            Sent::Answered(a) if a.status < 300 && request.method == "GET" => Sent::Answered(a),
            _ => {
                self.1.replace(true);
                Sent::Unknown(format!("{request:?}"))
            }
        }
    }
}

#[test]
fn not_even_when_an_error_quotes_the_request() {
    let (desk, fake) = (Desk::new(), apple());
    let echo = Echo(&fake, RefCell::new(false));
    let env = |name: &str| Some(if name == "ASC_KEY" { key() } else { PASSWORD.to_owned() });
    let mut said = String::new();
    let args = ["fill".to_owned(), desk.dir.join("brief.toml").display().to_string()];
    let code = run(
        &args,
        &Outside {
            env: &env,
            wire: Some(&echo),
            pace: FAST,
            now: &|| 0,
            person: None,
            hidden: app_store::secrets::Secrets::default(),
            programs: app_store::programs::Programs::only_from(desk.dir.clone()),
            keeps: Some(desk.keeps()),
            page: None,
        },
        &mut |l| said += &format!("{l}\n"),
    );
    assert!(*echo.1.borrow() && said.contains("[hidden]"), "{said}");
    let said = said.replace("Bearer [hidden]", "");
    clean(&Ran { code, said });
}
