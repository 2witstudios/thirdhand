//! A program that has nothing to do with the engine: its own tools, words and answers.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use asking::{About, Answer, Chat, Done, Place, Program, Question, Rule, Why, Word};
use serde_json::{Value, json};

fn rule() -> Rule {
    let shop = Place::App("com.example.shop".to_owned(), "Shop".to_owned());
    Rule::Both("publish".to_owned(), shop, None)
}

/// Changes a price, if the person says so.
struct Shop {
    job: bool,
    always: bool,
    /// Whatever asks is stopped by the time it asks.
    stopped: bool,
    most: Duration,
    /// Hears how each question ended.
    over: Sender<String>,
}

impl Program for Shop {
    type Use = String;
    type Caller = String;

    fn about(&self) -> About {
        About {
            name: "shop",
            title: "Shop",
            version: "7",
            instructions: "`price` changes a price.",
            tools: json!([{"name": "price"}]),
            extensions: json!({"com.example/shop": {}}),
        }
    }

    fn read(&self, tool: &str, given: &Value) -> Option<Result<String, String>> {
        let to = given["to"].as_str().map(str::to_owned);
        (tool == "price").then(|| to.ok_or_else(|| "`price` needs `to`.".to_owned()))
    }

    /// It believes everyone but who says that nobody may.
    fn caller(&self, says: &str, given: Option<&Value>) -> Result<String, String> {
        if given.is_some_and(|g| g == "nobody") { Err("Nobody may.".to_owned()) } else { Ok(says.to_owned()) }
    }

    fn run(&self, to: &String, caller: String, chat: &Chat<'_, String>) -> Done {
        assert_ne!(to, "nonsense");
        let question = Question::new(&format!("Set the price to {to}?"), "Shop");
        let question = question.map(|q| if self.job { q.for_the_job() } else { q });
        let question = question.map(|q| if self.always { q.for_good(rule()) } else { q });
        let answer = match question {
            Some(q) if chat.says_it_asks() => format!("{:?}", chat.ask(&q, self.most, &|| self.stopped)),
            Some(_) => "can't ask".to_owned(),
            None => "too long".to_owned(),
        };
        let _ = self.over.send(answer.clone());
        Done { text: format!("{caller}: {answer}"), ..Done::default() }
    }
}

struct Client {
    to: PipeWriter,
    from: BufReader<PipeReader>,
    marks: bool,
    /// What it says of the agent.
    caller: Value,
}

impl Client {
    fn new(shop: Shop, marks: bool) -> Client {
        let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        std::thread::spawn(move || asking::serve(&shop, BufReader::new(theirs), out));
        Client { to, from: BufReader::new(from), marks, caller: json!("somebody") }
    }

    fn ask(&mut self, method: &str, mut params: Value) -> Value {
        let can = if self.marks {
            json!({"elicitation": {}, "extensions": {"dev.purepoint/person-only": {}}})
        } else {
            json!({"elicitation": {}})
        };
        params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": can,
            "io.modelcontextprotocol/clientInfo": {"name": "tests"}, "dev.purepoint/caller": self.caller});
        writeln!(self.to, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
            .unwrap();
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].take()
    }

    /// Asks for this price, and answers the question so.
    fn price(&mut self, answer: Value) -> (Value, String) {
        let call = json!({"name": "price", "arguments": {"to": "4.99"}});
        let asked = self.ask("tools/call", call.clone());
        if asked["resultType"] == "complete" {
            return (Value::Null, asked["content"][0]["text"].as_str().unwrap().to_owned());
        }
        let mut again = call;
        again["requestState"] = asked["requestState"].clone();
        again["inputResponses"] = json!({"allow": answer});
        let done = self.ask("tools/call", again);
        let text = done["content"][0]["text"].as_str().unwrap().to_owned();
        (asked["inputRequests"]["allow"]["params"].clone(), text)
    }
}

fn yes(word: &str) -> Value {
    json!({"action": "accept", "content": {"allow": word}, "_meta": {"dev.purepoint/answered-by": "person"}})
}

fn shop() -> Shop {
    Shop { job: false, always: false, stopped: false, most: Duration::from_secs(60), over: channel().0 }
}

#[test]
fn it_is_known_by_what_the_program_says() {
    let mut c = Client::new(shop(), true);
    let about = c.ask("server/discover", json!({}));
    assert_eq!(about["capabilities"], json!({"tools": {}, "extensions": {"com.example/shop": {}}}));
    assert_eq!(about["instructions"], "`price` changes a price.");
    let server = &about["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert_eq!(*server, json!({"name": "shop", "title": "Shop", "version": "7"}));
    assert_eq!(c.ask("tools/list", json!({}))["tools"], json!([{"name": "price"}]));
}

/// A yes that is offered comes back as itself, and one that isn't offered is nobody's.
#[test]
fn only_what_is_offered_is_an_answer() {
    let words = [(Word::Once, "once"), (Word::Job, "job"), (Word::Always, "always")];
    for (job, always) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut c = Client::new(Shop { job, always, ..shop() }, true);
        let offered = [true, job, always];
        for ((word, text), offered) in words.into_iter().zip(offered) {
            let (question, said) = c.price(yes(text));
            let answer = if offered { Answer::Yes(word) } else { Answer::Unanswered(Why::Nobody) };
            assert_eq!(said, format!("tests: {answer:?}"));
            assert_eq!(question["message"], "Set the price to 4.99?");
            let named = words.iter().zip([true, job, always]).filter(|w| w.1).map(|w| w.0.1);
            assert_eq!(
                question["requestedSchema"]["properties"]["allow"]["enum"],
                json!(named.collect::<Vec<_>>())
            );
            // "always" may only be offered with the rule that it makes, and the rule only with "always".
            let mark = &question["_meta"]["dev.purepoint/person-only"];
            let rule = if always {
                json!({"what": "publish", "app": "com.example.shop", "app_name": "Shop"})
            } else {
                Value::Null
            };
            assert_eq!((&mark["app"], &mark["rule"]), (&json!("Shop"), &rule));
        }
        // Never is a no like any other here. It is no word of its own.
        let mut no = yes("never");
        assert_eq!(c.price(no.clone()).1, "tests: Unanswered(Nobody)");
        no["action"] = json!("decline");
        assert_eq!(c.price(no).1, "tests: No");
        // Without the person's name on it, no word is one.
        let mut unsigned = yes("once");
        unsigned["_meta"] = json!({});
        assert_eq!(c.price(unsigned).1, "tests: Unanswered(Nobody)");
    }
}

/// The program says whom it listens to, with every request: also with one that brings an answer. What was asked about
/// ends as if the person couldn't be asked, and the agent hears why.
#[test]
fn whoever_is_not_listened_to_brings_no_answer() {
    let mut c = Client::new(shop(), true);
    let call = json!({"name": "price", "arguments": {"to": "4.99"}});
    let mut again = call.clone();
    again["requestState"] = c.ask("tools/call", call.clone())["requestState"].clone();
    again["inputResponses"] = json!({"allow": yes("once")});
    c.caller = json!("nobody");
    let refused = c.ask("tools/call", again)["content"][0]["text"].clone();
    assert_eq!(
        refused,
        "Nobody may. The answer that came with it doesn't count.\n\ntests: Unanswered(Nobody)"
    );
    let refused = c.ask("tools/call", call);
    assert_eq!((&refused["content"][0]["text"], &refused["isError"]), (&json!("Nobody may."), &json!(true)));
}

#[test]
fn a_program_learns_that_it_cannot_ask() {
    let mut c = Client::new(shop(), false);
    assert_eq!(c.price(Value::Null).1, "tests: can't ask");
    let mut slow = Client::new(Shop { most: Duration::from_millis(20), ..shop() }, true);
    let call = json!({"name": "price", "arguments": {"to": "4.99"}});
    let state = slow.ask("tools/call", call.clone())["requestState"].clone();
    std::thread::sleep(Duration::from_millis(200));
    let mut again = call;
    (again["requestState"], again["inputResponses"]) = (state, json!({"allow": yes("once")}));
    assert_eq!(
        slow.ask("tools/call", again)["content"][0]["text"],
        "tests: Unanswered(Timeout)",
        "a late yes is none"
    );
}

#[test]
fn a_question_is_shown_whole_or_not_at_all() {
    assert!(Question::new(&"a".repeat(300), "").is_some());
    assert_eq!(Question::new(&"a".repeat(301), ""), None);
    let sly = Question::new("Set it\nto 1\u{202e}?", "Shop");
    assert_eq!(sly, Question::new("Set it to 1 ?", "Shop"));
}

/// The program doesn't look whether anyone still wants the answer. The question ends all the same.
#[test]
fn a_question_ends_with_its_client() {
    let (over, ended) = channel();
    let mut c = Client::new(Shop { over, ..shop() }, true);
    let asked = c.ask("tools/call", json!({"name": "price", "arguments": {"to": "4.99"}}));
    assert_eq!(asked["resultType"], "input_required");
    drop(c);
    assert_eq!(ended.recv_timeout(Duration::from_secs(10)).unwrap(), "Unanswered(Withdrawn)");
}

/// Nobody hears that the person let the time run out when something else ended it. Nor is anybody shown what was over from
/// the first, however the threads take turns.
#[test]
fn a_question_that_a_stop_ends_is_withdrawn() {
    let (over, ended) = channel();
    let mut c = Client::new(Shop { stopped: true, over, ..shop() }, true);
    for _ in 0..500 {
        let done = c.ask("tools/call", json!({"name": "price", "arguments": {"to": "4.99"}}));
        assert_eq!(done["resultType"], "complete", "{done}");
        assert_eq!(ended.recv_timeout(Duration::from_secs(10)).unwrap(), "Unanswered(Withdrawn)");
    }
}

/// More often than there are places for calls: none is kept by one that broke.
#[test]
fn a_program_that_breaks_still_answers() {
    let mut c = Client::new(shop(), true);
    for _ in 0..40 {
        let done = c.ask("tools/call", json!({"name": "price", "arguments": {"to": "nonsense"}}));
        assert_eq!(done["isError"], true, "{done}");
    }
    assert_eq!(c.price(yes("once")).1, "tests: Yes(Once)");
}

/// Any program can choose the name it shows, and the person decides about "always" by it.
#[test]
fn always_isnt_offered_for_a_name_that_cant_be_shown() {
    let ask = |name: &str| {
        let place = Place::App("com.example.shop".to_owned(), name.to_owned());
        Question::new("Sell it?", "Shop").unwrap().for_good(Rule::Place(place))
    };
    let plain = Question::new("Sell it?", "Shop").unwrap();
    assert_ne!(ask(&"a".repeat(100)), plain);
    for name in ["", " \u{202e} ", &"a".repeat(101)] {
        assert_eq!(ask(name), plain, "{name}");
    }
}

/// Nobody can show a card that was never sent, so to any other question this is no answer at all.
#[test]
fn a_plain_question_isnt_asked_in_another_way() {
    for (why, answer) in [("plan", Why::Plan), ("invalid", Why::Invalid)] {
        let mut c = Client::new(shop(), true);
        let unshown = json!({"action": "cancel", "_meta": {"dev.purepoint/unanswered": why}});
        let (question, said) = c.price(unshown);
        assert_eq!(said, format!("tests: {:?}", Answer::Unanswered(answer)));
        assert_eq!(question["_meta"]["dev.purepoint/person-only"], json!({"app": "Shop"}));
    }
}
