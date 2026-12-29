//! A question at the person's phones and in the program's own window at once. The cipher is made up, so that this runs
//! everywhere: what the system's own does is tested where the system is.
#![allow(clippy::unwrap_used, clippy::panic)]

mod made_up;

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use asking::{About, Answer, Chat, Crypto, Done, Key, Phones, Program, Signed, Stops, Told, Word};
use made_up::{Fake, decoded, encoded, key, point};
use serde_json::{Value, json};

const ENDED: &str = "notifications/dev.thirdhand/ended";
/// How long nothing has to come for there to be nothing.
const QUIET: Duration = Duration::from_millis(150);

/// What the person does at the computer, and the phones that are connected.
struct Here {
    window: Option<Answer>,
    stops: Option<Stops>,
    keys: Vec<Key>,
}

struct Shop {
    here: Arc<Mutex<Here>>,
    most: Duration,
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
            Answer::Yes(Word::Once) => "done".to_owned(),
            Answer::Unanswered(why) => why.words().to_owned(),
            other => format!("{other:?}"),
        };
        Done { text, ..Done::default() }
    }
}

struct Client {
    to: PipeWriter,
    lines: std::sync::mpsc::Receiver<Value>,
    here: Arc<Mutex<Here>>,
    can: Value,
    count: u64,
}

/// A question that has come: its state, its ID, and how it travelled.
struct Asked {
    request: u64,
    state: Value,
    id: String,
    text: String,
}

impl Client {
    fn new(most: Duration) -> Client {
        let ((theirs, to), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        let here = Arc::new(Mutex::new(Here { window: None, stops: None, keys: vec![key(1), key(2)] }));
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

    fn sends(&mut self, more: &Value) -> u64 {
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

    fn next(&self) -> Value {
        self.lines.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    fn quiet(&self) {
        let came = self.lines.recv_timeout(QUIET);
        assert!(came.is_err(), "{came:?}");
    }

    fn asked(&mut self) -> Asked {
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
    fn back(&mut self, asked: &Asked, answer: Value) -> u64 {
        self.sends(&json!({"requestState": asked.state, "inputResponses": {"allow": answer}}))
    }

    /// The next line, which has to be the result of this request.
    fn result(&self, of: u64) -> String {
        let came = self.next();
        assert_eq!(came["id"], of, "{came}");
        came["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{came}")).to_owned()
    }

    fn is_told(&self, asked: &Asked, how: &str) {
        let came = self.next();
        assert_eq!((&came["method"], &came["params"]), (&json!(ENDED), &json!({"id": asked.id, "how": how})));
    }

    fn does(&self, what: impl FnOnce(&mut Here)) {
        what(&mut self.here.lock().unwrap());
    }
}

/// What the phone with this key signs for that question.
fn yes(asked: &Asked, of: u8) -> Value {
    let hash = Fake.hash(&decoded(&asked.text)).unwrap();
    let said = Fake.hash(&[b"dev.thirdhand/answer/1\0", &hash[..], &[1]].concat()).unwrap();
    let signature = encoded(&[&said[..], &point(of)[1..33]].concat());
    let signed = json!({"key": key(of).id(), "signature": signature});
    json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.thirdhand/signed": signed}})
}

fn heard(id: &str) -> Value {
    json!({"action": "cancel", "_meta": {"dev.thirdhand/ended": id}})
}

const LONG: Duration = Duration::from_secs(60);

#[test]
fn it_goes_out_as_the_contract_has_it() {
    let mut c = Client::new(LONG);
    c.sends(&json!({}));
    let result = c.next()["result"].take();
    let asks = &result["inputRequests"]["allow"];
    assert_eq!(
        (&result["resultType"], &asks["method"]),
        (&json!("input_required"), &json!("elicitation/create"))
    );
    let params = &asks["params"];
    assert_eq!(
        params["message"],
        "An agent needs your leave. Answer on your phone, or in thirdhand's window on the PC."
    );
    assert_eq!(params["requestedSchema"]["properties"]["allow"]["enum"], json!(["once"]));
    let meta = params["_meta"].as_object().unwrap();
    assert_eq!(meta.len(), 2, "nothing that anyone else would answer: {meta:?}");
    assert_eq!(meta["dev.thirdhand/keys"], json!([key(1).id(), key(2).id()]));
}

/// A client that doesn't say that it takes it to a phone, or can't show a form, never gets one.
#[test]
fn only_a_client_that_names_it_is_asked() {
    for can in [
        json!({"elicitation": {}}),
        json!({"elicitation": {}, "extensions": {"dev.purepoint/resting-question": {}, "dev.purepoint/person-only": {}}}),
        json!({"extensions": {"dev.purepoint/signed-question": {}}}),
        json!({"elicitation": {"url": {}}, "extensions": {"dev.purepoint/signed-question": {}}}),
    ] {
        let mut c = Client::new(LONG);
        c.can = can;
        let call = c.sends(&json!({}));
        assert_eq!(c.result(call), "only the window", "{}", c.can);
    }
}

#[test]
fn a_right_yes_is_done_once() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    let sent = c.back(&asked, yes(&asked, 2));
    assert_eq!(c.result(sent), "done");
    // The same once more finds nothing that waits.
    c.back(&asked, yes(&asked, 2));
    let refused = c.next();
    assert_eq!(refused["error"]["data"], json!({"dev.thirdhand/refused": true}), "{refused}");
    c.quiet();
}

/// A wrong yes is none: nothing is done, the request waits, and the window can still answer.
#[test]
fn a_wrong_yes_leaves_it_open() {
    let taken = |yes: &Value, path: &str, to: Value| {
        let mut other = yes.clone();
        *other.pointer_mut(path).unwrap() = to;
        other
    };
    type Wrongs = fn(&Asked, &dyn Fn(&Value, &str, Value) -> Value) -> Value;
    let wrongs: [(&str, Wrongs); 7] = [
        ("a phone that isn't connected", |asked, _| yes(asked, 3)),
        ("another phone's name", |asked, taken| {
            taken(&yes(asked, 1), "/_meta/dev.thirdhand~1signed/key", json!(key(2).id()))
        }),
        ("a word that isn't offered", |asked, taken| taken(&yes(asked, 1), "/content/allow", json!("job"))),
        ("PurePoint's word for it", |_, _| {
            let by = json!({"dev.purepoint/answered-by": "person"});
            json!({"action": "accept", "content": {"allow": "once"}, "_meta": by})
        }),
        ("a field that isn't known", |asked, _| {
            let mut more = yes(asked, 1);
            more["by"] = json!("person");
            more
        }),
        ("the end of another question", |_, _| heard("AAAA")),
        ("its own end, which nobody told of", |asked, _| heard(&asked.id)),
    ];
    for (what, wrong) in wrongs {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        let sent = c.back(&asked, wrong(&asked, &taken));
        c.quiet();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        assert_eq!(c.result(sent), "done", "{what}");
        c.quiet();
    }
}

#[test]
fn a_phone_that_is_taken_off_says_nothing_more() {
    let mut c = Client::new(Duration::from_millis(400));
    let asked = c.asked();
    c.does(|here| here.keys.truncate(1));
    let sent = c.back(&asked, yes(&asked, 2));
    assert_eq!(c.result(sent), "The person was asked and didn't answer in time");
}

#[test]
fn a_no_and_a_plain_cancel_end_it() {
    for (action, says) in
        [("decline", "The person couldn't be asked, or said no"), ("cancel", "The person couldn't be asked")]
    {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        let sent = c.back(&asked, json!({"action": action}));
        assert_eq!(c.result(sent), says);
        c.quiet();
    }
}

/// After each of these the client asks for the result, which is only words. A yes that comes in place of that is late.
#[test]
fn an_end_without_an_answer_is_told_and_nothing_is_done() {
    for late in [false, true] {
        for (how, stops, says) in [
            ("time", None, "The person was asked and didn't answer in time"),
            ("stopped", Some(Stops::Stopped), "The question was withdrawn before the person answered it"),
            ("locked", Some(Stops::Locked), "The computer was locked before this could be done"),
        ] {
            let mut c = Client::new(if stops.is_none() { Duration::from_millis(200) } else { LONG });
            let asked = c.asked();
            c.does(|here| here.stops = stops);
            c.is_told(&asked, how);
            // Unlocked again, and a yes in the window: neither brings it back.
            c.does(|here| (here.stops, here.window) = (None, Some(Answer::Yes(Word::Once))));
            let sent = c.back(&asked, if late { yes(&asked, 1) } else { heard(&asked.id) });
            assert_eq!(c.result(sent), says);
            c.quiet();
        }
    }
}

#[test]
fn an_answer_in_the_window_ends_it_at_the_phones() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.window = Some(Answer::No));
    c.is_told(&asked, "window");
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "No");

    // A yes is done once the client is there to hear of it, and an answer that crosses it is as good.
    for crosses in [false, true] {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        c.is_told(&asked, "window");
        c.quiet();
        let sent = c.back(&asked, if crosses { yes(&asked, 1) } else { heard(&asked.id) });
        assert_eq!(c.result(sent), "done");
    }
}

/// The window's yes at the last moment keeps its 10 seconds.
#[test]
fn a_yes_in_the_window_outlasts_the_time_of_the_question() {
    let mut c = Client::new(Duration::from_millis(400));
    let asked = c.asked();
    std::thread::sleep(Duration::from_millis(100));
    c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
    c.is_told(&asked, "window");
    std::thread::sleep(Duration::from_millis(600));
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "done");
}

#[test]
fn a_yes_in_the_window_is_lost_by_a_lock_a_no_or_the_wrong_word() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
    c.is_told(&asked, "window");
    c.does(|here| here.stops = Some(Stops::Locked));
    std::thread::sleep(QUIET);
    c.does(|here| here.stops = None);
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "The computer was locked before this could be done");

    for wrong in [json!({"action": "cancel"}), json!({"action": "decline"}), heard("AAAA")] {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        c.is_told(&asked, "window");
        let sent = c.back(&asked, wrong.clone());
        assert_eq!(c.result(sent), "The person couldn't be asked", "{wrong}");
    }
}

/// Nobody would hear that it was done, so it isn't.
#[test]
fn a_yes_in_the_window_waits_ten_seconds() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
    c.is_told(&asked, "window");
    let since = Instant::now();
    std::thread::sleep(Duration::from_millis(10_400));
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "The person couldn't be asked", "after {:?}", since.elapsed());
}

#[test]
fn a_cancelled_call_ends_it_without_a_word() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    let params = json!({"requestId": asked.request});
    writeln!(c.to, "{}", json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": params}))
        .unwrap();
    c.quiet();
    c.back(&asked, yes(&asked, 1));
    assert_eq!(c.next()["error"]["data"], json!({"dev.thirdhand/refused": true}));
}
