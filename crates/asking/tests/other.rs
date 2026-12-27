//! A program that has nothing to do with the engine: its own tools, words and answers.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::time::Duration;

use asking::{About, Answer, Chat, Done, Program, Question, Word};
use serde_json::{Value, json};

/// Changes a price, if the person says so.
struct Shop {
    offers: Vec<Word>,
    most: Duration,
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

    fn caller(&self, says: &str) -> String {
        says.to_owned()
    }

    fn run(&self, to: &String, caller: String, chat: &Chat<'_>) -> Done {
        let question = Question::new(&format!("Set the price to {to}?"), "Shop", &self.offers);
        let answer = match question {
            Some(q) if chat.says_it_asks() => format!("{:?}", chat.ask(&q, self.most, &|| chat.ended())),
            Some(_) => "can't ask".to_owned(),
            None => "too long".to_owned(),
        };
        Done { text: format!("{caller}: {answer}"), failed: false }
    }
}

struct Client {
    to: PipeWriter,
    from: BufReader<PipeReader>,
    marks: bool,
}

impl Client {
    fn new(shop: Shop, marks: bool) -> Client {
        let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        std::thread::spawn(move || asking::serve(&shop, BufReader::new(theirs), out));
        Client { to, from: BufReader::new(from), marks }
    }

    fn ask(&mut self, method: &str, mut params: Value) -> Value {
        let can = if self.marks {
            json!({"elicitation": {}, "extensions": {"dev.purepoint/person-only": {}}})
        } else {
            json!({"elicitation": {}})
        };
        params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": can,
            "io.modelcontextprotocol/clientInfo": {"name": "tests"}});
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

fn shop(offers: &[Word]) -> Shop {
    Shop { offers: offers.to_vec(), most: Duration::from_secs(5) }
}

#[test]
fn it_is_known_by_what_the_program_says() {
    let mut c = Client::new(shop(&[Word::Once]), true);
    let about = c.ask("server/discover", json!({}));
    assert_eq!(about["capabilities"], json!({"tools": {}, "extensions": {"com.example/shop": {}}}));
    assert_eq!(about["instructions"], "`price` changes a price.");
    let server = &about["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert_eq!(*server, json!({"name": "shop", "title": "Shop", "version": "7"}));
    assert_eq!(c.ask("tools/list", json!({}))["tools"], json!([{"name": "price"}]));
}

/// Every word that is offered comes back as itself, and one that isn't offered is nobody's.
#[test]
fn only_what_is_offered_is_an_answer() {
    let all = [(Word::Once, "once"), (Word::Job, "job"), (Word::Always, "always"), (Word::Never, "never")];
    for (offered, _) in all {
        let mut c = Client::new(shop(&[offered]), true);
        for (word, text) in all {
            let (question, said) = c.price(yes(text));
            let answer = if word == offered { Answer::Said(word) } else { Answer::Nobody };
            assert_eq!(said, format!("tests: {answer:?}"));
            assert_eq!(question["message"], "Set the price to 4.99?");
        }
    }
    let mut c = Client::new(shop(&all.map(|a| a.0)), true);
    let (question, said) = c.price(yes("job"));
    let offers = &question["requestedSchema"]["properties"]["allow"]["enum"];
    assert_eq!((offers, said.as_str()), (&json!(["once", "job", "always", "never"]), "tests: Said(Job)"));
    // Without the person's name on it, no word is one.
    let mut unsigned = yes("once");
    unsigned["_meta"] = json!({});
    assert_eq!(c.price(unsigned).1, "tests: Nobody");
}

#[test]
fn a_program_learns_that_it_cannot_ask() {
    let mut c = Client::new(shop(&[Word::Once]), false);
    assert_eq!(c.price(Value::Null).1, "tests: can't ask");
    let mut slow = Client::new(Shop { most: Duration::from_millis(20), ..shop(&[Word::Once]) }, true);
    let call = json!({"name": "price", "arguments": {"to": "4.99"}});
    let state = slow.ask("tools/call", call.clone())["requestState"].clone();
    std::thread::sleep(Duration::from_millis(200));
    let mut again = call;
    (again["requestState"], again["inputResponses"]) = (state, json!({"allow": yes("once")}));
    assert_eq!(slow.ask("tools/call", again)["content"][0]["text"], "tests: Nothing", "a late yes is none");
}

#[test]
fn a_question_is_shown_whole_or_not_at_all() {
    assert!(Question::new(&"a".repeat(300), "", &[Word::Once]).is_some());
    assert_eq!(Question::new(&"a".repeat(301), "", &[Word::Once]), None);
    let sly = Question::new("Set it\nto 1\u{202e}?", "Shop", &[Word::Once]);
    assert_eq!(sly, Question::new("Set it to 1 ?", "Shop", &[Word::Once]));
}
