//! What a client is told goes out one after another. What takes long, or is over by its turn, holds nothing up.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use asking::{About, Chat, Done, Program, Question};
use serde_json::{Value, json};

const LONG: Duration = Duration::from_secs(10);

/// Its tools are `ask`, `elsewhere` and `long`, whose answer fills a pipe.
struct Three {
    /// How long it looks for why it asks elsewhere.
    looks: Duration,
}

impl Program for Three {
    type Use = String;
    type Caller = ();

    fn about(&self) -> About {
        let (name, extensions) = ("three", json!({}));
        About { name, title: "Three", version: "1", instructions: "", tools: json!([]), extensions }
    }

    fn read(&self, tool: &str, _: &Value) -> Option<Result<String, String>> {
        Some(Ok(tool.to_owned()))
    }

    fn caller(&self, _: &str, _: Option<&Value>) -> Result<(), String> {
        Ok(())
    }

    fn why_elsewhere(&self) -> String {
        std::thread::sleep(self.looks);
        "it was found".to_owned()
    }

    fn run(&self, tool: &String, (): (), chat: &Chat<'_, ()>) -> Done {
        let text = match &**tool {
            "long" => "long ".repeat(100_000),
            "elsewhere" => {
                chat.asks_elsewhere(None, Duration::from_secs(60));
                std::thread::sleep(self.looks);
                String::new()
            }
            _ => format!("{:?}", chat.ask(&Question::new("Now?", "").unwrap(), LONG, &|| false)),
        };
        Done { text, ..Done::default() }
    }
}

fn client(looks: Duration) -> (PipeWriter, PipeReader) {
    let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
    std::thread::spawn(move || asking::serve(&Three { looks }, BufReader::new(theirs), out));
    (to, from)
}

fn hears(from: PipeReader) -> Receiver<Value> {
    let (tell, heard) = channel();
    let read = move |line: std::io::Result<String>| tell.send(serde_json::from_str(&line.unwrap()).unwrap());
    std::thread::spawn(move || BufReader::new(from).lines().all(|line| read(line).is_ok()));
    heard
}

fn call(to: &mut PipeWriter, id: u64, tool: &str) {
    let can = json!({"elicitation": {}, "extensions": {"dev.purepoint/person-only": {}}});
    let meta = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28", "progressToken": id,
        "io.modelcontextprotocol/clientCapabilities": can});
    let params = json!({"name": tool, "arguments": {}, "_meta": meta});
    writeln!(to, "{}", json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params}))
        .unwrap();
}

/// Another call's question waits a second for that at most, and the window is told of all the same.
#[test]
fn a_reason_that_takes_long_to_find_is_not_waited_for() {
    for (looks, why) in [(3_000, "it can't tell that this client speaks for you"), (0, "it was found")] {
        let (mut to, from) = client(Duration::from_millis(looks));
        let (heard, began) = (hears(from), Instant::now());
        call(&mut to, 1, "elsewhere");
        std::thread::sleep(Duration::from_millis(50));
        call(&mut to, 2, "ask");
        let mut news = Vec::new();
        while news.iter().all(|m: &Value| m["id"] != 2) {
            news.push(heard.recv_timeout(LONG).unwrap());
        }
        assert!(began.elapsed() < Duration::from_millis(2_500), "{:?}", began.elapsed());
        assert_eq!(news[0]["params"]["_meta"]["dev.purepoint/asked-in-window"]["why"], why, "{news:?}");
    }
}

/// Its question had left the queue, and something long is still going out.
#[test]
fn a_question_that_is_cancelled_just_before_it_goes_out_stays_here() {
    let (mut to, from) = client(Duration::ZERO);
    call(&mut to, 1, "long");
    std::thread::sleep(Duration::from_millis(300));
    call(&mut to, 2, "ask");
    std::thread::sleep(Duration::from_millis(300));
    let gone = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 2}});
    writeln!(to, "{gone}").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let heard = hears(from);
    assert_eq!(heard.recv_timeout(LONG).unwrap()["id"], 1);
    call(&mut to, 3, "ask");
    assert_eq!(heard.recv_timeout(LONG).unwrap()["id"], 3);
}
