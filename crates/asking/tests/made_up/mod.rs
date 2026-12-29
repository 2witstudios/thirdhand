//! A program that asks at phones, and its client.

mod cipher;

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use asking::{About, Answer, Chat, Done, Key, Phones, Program, Signed, Stops, Told, Word};
use serde_json::{Value, json};

pub(crate) use cipher::{Fake, decoded, heard, key, signs};

pub(crate) const ENDED: &str = "notifications/dev.thirdhand/ended";
/// How long nothing has to come for there to be nothing.
pub(crate) const QUIET: Duration = Duration::from_millis(150);

/// What the person does at the computer, and the phones that are connected.
pub(crate) struct Here {
    pub(crate) window: Option<Answer>,
    pub(crate) stops: Option<Stops>,
    pub(crate) keys: Vec<Key>,
    /// They say no in the window just as a phone's answer is read.
    pub(crate) minds: bool,
    /// How often the step was done.
    pub(crate) done: u32,
}

pub(crate) struct Shop {
    pub(crate) here: Arc<Mutex<Here>>,
    pub(crate) most: Duration,
}

impl Program for Shop {
    type Use = Value;
    type Caller = ();

    fn about(&self) -> About {
        let (tools, extensions) = (json!([]), json!({}));
        About { name: "shop", title: "Shop", version: "7", instructions: "", tools, extensions }
    }

    fn read(&self, _: &str, given: &Value) -> Option<Result<Value, String>> {
        Some(Ok(given.clone()))
    }

    fn caller(&self, _: &str, _: Option<&Value>) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, _: &Value, (): (), chat: &Chat<'_, ()>) -> Done {
        if !chat.says_it_reaches_phones() {
            return Done { text: "only the window".to_owned(), ..Done::default() };
        }
        let words = ["Click it.".to_owned()];
        let told = Told { computer: "PC", heading: "An agent asks:", words: &words, job: false, ends: 9 };
        let question = Signed::new(&told, &Fake).unwrap();
        let answer = chat.ask_phones(
            &Phones {
                question: &question,
                keys: &|| {
                    let mut here = self.here.lock().unwrap();
                    if here.minds {
                        here.window = Some(Answer::No);
                    }
                    here.keys.clone()
                },
                window: &|| self.here.lock().unwrap().window,
                stops: &|| self.here.lock().unwrap().stops,
                most: self.most,
            },
            &Fake,
        );
        let text = match answer {
            Answer::Yes(Word::Once) => {
                self.here.lock().unwrap().done += 1;
                "done".to_owned()
            }
            Answer::Unanswered(why) => why.words().to_owned(),
            other => format!("{other:?}"),
        };
        Done { text, ..Done::default() }
    }
}

pub(crate) struct Client {
    pub(crate) to: PipeWriter,
    pub(crate) lines: std::sync::mpsc::Receiver<Value>,
    pub(crate) here: Arc<Mutex<Here>>,
    pub(crate) can: Value,
    pub(crate) count: u64,
}

/// A question that has come: its state, its ID, and how it travelled.
pub(crate) struct Asked {
    pub(crate) request: u64,
    pub(crate) state: Value,
    pub(crate) id: String,
    pub(crate) text: String,
}

impl Client {
    pub(crate) fn new(most: Duration) -> Client {
        let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        let here = Arc::new(Mutex::new(Here {
            window: None,
            stops: None,
            keys: vec![key(1), key(2)],
            minds: false,
            done: 0,
        }));
        let shop = Shop { here: Arc::clone(&here), most };
        std::thread::spawn(move || asking::serve(&shop, BufReader::new(theirs), out));
        let (tell, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let from: BufReader<PipeReader> = BufReader::new(from);
            for line in from.lines().map_while(Result::ok) {
                let _ = tell.send(serde_json::from_str(&line).unwrap());
            }
        });
        let can = json!({"elicitation": {}, "extensions": {"dev.purepoint/signed-question": {}}});
        Client { to, lines, here, can, count: 0 }
    }

    pub(crate) fn sends(&mut self, more: &Value) -> u64 {
        self.count += 1;
        let mut params = json!({"name": "act", "arguments": {"a": 1}, "_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": self.can}});
        for (name, value) in more.as_object().unwrap() {
            params[name] = value.clone();
        }
        let line = json!({"jsonrpc": "2.0", "id": self.count, "method": "tools/call", "params": params});
        writeln!(self.to, "{line}").unwrap();
        self.count
    }

    pub(crate) fn cancels(&mut self, request: u64) {
        let params = json!({"requestId": request});
        let line = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": params});
        writeln!(self.to, "{line}").unwrap();
    }

    pub(crate) fn next(&self) -> Value {
        self.lines.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    pub(crate) fn quiet(&self) {
        let came = self.lines.recv_timeout(QUIET);
        assert!(came.is_err(), "{came:?}");
    }

    pub(crate) fn asked(&mut self) -> Asked {
        let request = self.sends(&json!({}));
        let result = self.next()["result"].take();
        let meta = &result["inputRequests"]["allow"]["params"]["_meta"];
        let text = meta["dev.thirdhand/question"].as_str().unwrap().to_owned();
        let read: Value = serde_json::from_slice(&decoded(&text)).unwrap();
        assert_eq!(read["offers"], json!(["once"]));
        let id = read["id"].as_str().unwrap().to_owned();
        Asked { request, state: result["requestState"].clone(), id, text }
    }

    /// Sends the call again with this answer.
    pub(crate) fn back(&mut self, asked: &Asked, answer: Value) -> u64 {
        self.sends(&json!({"requestState": asked.state, "inputResponses": {"allow": answer}}))
    }

    /// The next line, which has to be the result of this request.
    pub(crate) fn result(&self, of: u64) -> String {
        let came = self.next();
        assert_eq!(came["id"], of, "{came}");
        came["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{came}")).to_owned()
    }

    pub(crate) fn is_told(&self, asked: &Asked, how: &str) {
        let came = self.next();
        assert_eq!((&came["method"], &came["params"]), (&json!(ENDED), &json!({"id": asked.id, "how": how})));
    }

    pub(crate) fn does(&self, what: impl FnOnce(&mut Here)) {
        what(&mut self.here.lock().unwrap());
    }
}

/// What the phone with this key says to that question.
pub(crate) fn yes(asked: &Asked, of: u8) -> Value {
    signs(&asked.text, of)
}
