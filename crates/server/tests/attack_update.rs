//! What an update, a quit or a crash of the process that stays can lose or undo. Each test states what should be so.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use common::asking::{back, begin, says as answers};
use common::{Desk, LONG, has};
use hands::fake::apps;
use serde_json::{Value, json};
use server::link::{self, Want};

const SHORT: Duration = Duration::from_millis(300);

fn asks(desk: &Desk, want: Want) -> (Result<String, String>, (BufReader<PipeReader>, PipeWriter)) {
    let (from, mut to, _) = desk.connect(None);
    let mut from = BufReader::new(from);
    (link::ask(want, &mut from, &mut to), (from, to))
}

/// Any program can take the note away, and any can ask for `leave` or `quit`. Together that is no yes either.
#[test]
fn a_stop_outlives_an_update_though_its_note_was_taken_away() {
    for want in [Want::Leave, Want::Quit] {
        let mut desk = Desk::new(vec![apps::form(1)]);
        desk.host.stop();
        std::fs::remove_file(&desk.note).unwrap();
        assert!(!desk.client().look("Form").0, "still stopped");
        let (said, kept) = asks(&desk, want);
        assert!(said.is_ok());
        desk.host = Arc::new(Desk::host(&desk.fake, &desk.person, &desk.note));
        drop(kept);
        assert!(desk.host.is_stopped(), "after {want:?} it goes on without a yes");
    }
}

/// While nothing new may begin, whoever asks how it is hears so.
#[test]
fn a_host_that_takes_no_calls_does_not_say_that_it_is_ready() {
    let desk = Desk::new(vec![apps::form(1)]);
    let (said, _kept) = asks(&desk, Want::Leave);
    assert!(said.is_ok() && !desk.client().look("Form").0);
    assert_ne!(asks(&desk, Want::Status).0, Ok("ready".into()));
}

type Ends = (PipeReader, PipeWriter);

/// The agent's side of a relay: what it says, what it hears, and when the relay is over.
type Agent = (PipeWriter, Receiver<Value>, Receiver<Result<(), String>>);

fn relayed(join: impl FnMut() -> Result<Ends, String> + Send + 'static) -> Agent {
    let ((stdin, says), (hears, stdout)) = (pipe().unwrap(), pipe().unwrap());
    let ((tell, heard), (end, done)) = (channel(), channel());
    std::thread::spawn(move || end.send(server::relay((stdin, stdout), join)));
    std::thread::spawn(move || {
        for line in BufReader::new(hears).lines().map_while(Result::ok) {
            let _ = tell.send(serde_json::from_str(&line).unwrap());
        }
    });
    (says, heard, done)
}

/// Both sides of a link: the relay's, and the host's, which has said yes to the first line if `answers`.
fn link_of(answers: bool) -> (Ends, Ends) {
    let ((from_host, mut to_agent), (from_agent, to_host)) = (pipe().unwrap(), pipe().unwrap());
    if answers {
        writeln!(to_agent, "{}", json!({"ok": true, "text": ""})).unwrap();
    }
    ((from_host, to_host), (from_agent, to_agent))
}

/// The next process took the connection and says nothing: it hangs, or is being ended itself.
#[test]
fn an_agent_can_leave_while_the_next_host_does_not_answer() {
    let ((one, host), (two, _hangs)) = (link_of(true), link_of(false));
    let mut all = vec![Ok(two), Ok(one)];
    let (mut says, hears, done) = relayed(move || all.pop().unwrap());
    std::thread::sleep(SHORT);
    drop(host);
    std::thread::sleep(SHORT);
    writeln!(says, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).unwrap();
    std::thread::sleep(SHORT);
    drop(says);
    let ended = done.recv_timeout(LONG).is_ok();
    assert!(ended, "it stays for ever, and the agent heard {:?}", hears.try_recv());
}

/// The person ended it. Clients ping by themselves, and take back calls that got no answer.
#[test]
fn what_a_client_says_by_itself_does_not_start_it_again() {
    for message in [
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 9}}),
        json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    ] {
        let ((one, host), (two, _next)) = (link_of(true), link_of(true));
        let (tried, tries) = channel();
        let mut all = vec![Ok(two), Ok(one)];
        let (mut says, _hears, _done) = relayed(move || {
            tried.send(()).unwrap();
            all.pop().unwrap()
        });
        tries.recv_timeout(LONG).unwrap();
        // It ends once it has greeted the agent, not in the middle of that.
        std::thread::sleep(SHORT);
        drop(host);
        std::thread::sleep(SHORT);
        writeln!(says, "{message}").unwrap();
        assert!(tries.recv_timeout(SHORT).is_err(), "started by {message}");
    }
}

/// The process ended while a question was open in a chat. The steps before it were done.
#[test]
fn an_answer_that_comes_to_the_next_host_is_told_that_something_may_have_been_done() {
    let desk = Desk::new(vec![apps::form(1)]);
    let mut c = desk.friend();
    let asked = begin(&mut c);
    let next = Desk::new(vec![apps::form(1)]);
    let mut d = next.friend();
    let answer = back(&mut d, &asked["requestState"], answers("once"));
    let why = answer["error"]["message"].as_str().unwrap_or_default().to_owned();
    has(&why, "isn't known whether");
}
