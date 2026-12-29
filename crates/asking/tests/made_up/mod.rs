//! A program that asks at phones, its client, and a cipher that proves nothing. Base64url is written in another way here
//! than the one that is tested.

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use asking::{About, Answer, Chat, Crypto, Done, Key, Phones, Program, Signed, Stops, Told, Word};
use serde_json::{Value, json};

pub(crate) struct Fake;

impl Crypto for Fake {
    fn random(&self) -> Option<[u8; 32]> {
        static COUNT: Mutex<u8> = Mutex::new(0);
        let mut count = COUNT.lock().unwrap();
        *count += 1;
        Some([*count; 32])
    }
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        let mut all = [7_u8; 32];
        for (i, byte) in of.iter().enumerate() {
            all[i % 32] = all[i % 32].wrapping_mul(31).wrapping_add(*byte).wrapping_add(i as u8);
        }
        Some(all)
    }
    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
        signature[..32] == *hash && signature[32..] == key[1..33]
    }
}

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub(crate) fn encoded(bytes: &[u8]) -> String {
    let mut bits: String = bytes.iter().map(|b| format!("{b:08b}")).collect();
    bits.push_str(&"0".repeat((6 - bits.len() % 6) % 6));
    let letter = |i| char::from(LETTERS[usize::from_str_radix(&bits[i..i + 6], 2).unwrap()]);
    (0..bits.len()).step_by(6).map(letter).collect()
}

pub(crate) fn decoded(text: &str) -> Vec<u8> {
    let place = |c| LETTERS.iter().position(|l| *l == c).unwrap();
    let bits: String = text.bytes().map(|c| format!("{:06b}", place(c))).collect();
    let bytes = (0..bits.len() / 8).map(|i| u8::from_str_radix(&bits[i * 8..i * 8 + 8], 2).unwrap());
    bytes.collect()
}

pub(crate) fn point(of: u8) -> [u8; 65] {
    let mut point = [of; 65];
    point[0] = 4;
    point
}

pub(crate) fn key(of: u8) -> Key {
    Key::read(&encoded(&point(of)), &Fake).unwrap()
}

pub(crate) const ENDED: &str = "notifications/dev.thirdhand/ended";
/// How long nothing has to come for there to be nothing.
pub(crate) const QUIET: Duration = Duration::from_millis(150);

/// What the person does at the computer, and the phones that are connected.
pub(crate) struct Here {
    pub(crate) window: Option<Answer>,
    pub(crate) stops: Option<Stops>,
    pub(crate) keys: Vec<Key>,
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
                keys: &|| self.here.lock().unwrap().keys.clone(),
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
        let here =
            Arc::new(Mutex::new(Here { window: None, stops: None, keys: vec![key(1), key(2)], done: 0 }));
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

/// What the phone with this key signs for that question.
pub(crate) fn yes(asked: &Asked, of: u8) -> Value {
    let hash = Fake.hash(&decoded(&asked.text)).unwrap();
    let said = Fake.hash(&[b"dev.thirdhand/answer/1\0", &hash[..], &[1]].concat()).unwrap();
    let signature = encoded(&[&said[..], &point(of)[1..33]].concat());
    let signed = json!({"key": key(of).id(), "signature": signature});
    json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.thirdhand/signed": signed}})
}

pub(crate) fn heard(id: &str) -> Value {
    json!({"action": "cancel", "_meta": {"dev.thirdhand/ended": id}})
}
