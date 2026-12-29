//! A client that reads nothing. How much fits in a pipe is the system's affair, so it is full once a write of thirdhand's waits.

use std::io::{BufRead, BufReader, Read, Write, pipe};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use server::{Peer, Served};

use super::{Client, Desk, FRIEND, LONG, read};

pub fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// Each wait here has an end, and says what it was for.
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < LONG, "not within {LONG:?}: {what}");
        pause(10);
    }
}

pub fn soon<T: Send + 'static>(what: &str, does: impl FnOnce() -> T + Send + 'static) -> T {
    let (tell, told) = channel();
    std::thread::spawn(move || tell.send(does()));
    told.recv_timeout(LONG).unwrap_or_else(|_| panic!("not within {LONG:?}: {what}"))
}

pub fn over(end: &Receiver<Served>) -> Served {
    end.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("the connection never ended"))
}

/// thirdhand's side of the pipe to the client, and since when a write to it waits.
pub struct Out<W>(pub W, pub Waits);
pub type Waits = Arc<Mutex<Option<Instant>>>;

impl<W: Write> Write for Out<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        *self.1.lock().unwrap() = Some(Instant::now());
        let done = self.0.write(bytes);
        *self.1.lock().unwrap() = None;
        done
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// Whether a write has waited so long that there is no room.
pub fn stands(waits: &Waits) -> bool {
    waits.lock().unwrap().is_some_and(|since| since.elapsed() > Duration::from_millis(300))
}

/// A client that reads nothing until its test does. What it sends can have to wait as well, so that goes out on a thread of
/// its own, and closes with the last of it.
pub struct Mute {
    pub from: Box<dyn Read + Send>,
    pub to: Sender<String>,
    pub end: Receiver<Served>,
    waits: Waits,
}

impl Mute {
    pub fn new(desk: &Desk) -> Mute {
        let ((theirs, ours), (from, out)) = (pipe().unwrap(), pipe().unwrap());
        let (host, waits, (ended, end)) = (Arc::clone(&desk.host), Waits::default(), channel());
        let out = Out(out, Arc::clone(&waits));
        let peer = Peer { process: Some(FRIEND), token: None };
        std::thread::spawn(move || ended.send(host.serve(theirs, out, peer)));
        Mute::by(from, ours, end, waits)
    }

    /// With these ends of its own.
    pub fn by(
        from: impl Read + Send + 'static,
        mut ours: impl Write + Send + 'static,
        end: Receiver<Served>,
        waits: Waits,
    ) -> Mute {
        let (to, lines) = channel::<String>();
        std::thread::spawn(move || lines.iter().all(|line| writeln!(ours, "{line}").is_ok()));
        to.send(json!({"thirdhand": 1, "want": "mcp"}).to_string()).unwrap();
        Mute { from: Box::new(from), to, end, waits }
    }

    pub fn send(&self, (_, line): (u64, String)) {
        self.to.send(line).unwrap();
    }

    /// Asks on, once in so many milliseconds, until thirdhand can write no more. Gives how many it asked.
    pub fn fill(&self, every: u64, mut next: impl FnMut() -> (u64, String)) -> usize {
        let mut asked = 0;
        until("the pipe is full", || {
            let since = *self.waits.lock().unwrap();
            if since.is_none() {
                self.send(next());
                asked += 1;
                pause(every);
            }
            stands(&self.waits)
        });
        asked
    }

    /// Reads until its call is answered, or its user asked. It stays meanwhile: one that has gone is told nothing any more.
    pub fn answer(self) -> (String, Mute) {
        let Mute { from, to, end, waits } = self;
        let (said, from) = soon("the answer to its call", move || {
            let (mut from, mut line) = (BufReader::new(from), String::new());
            while !["input_required", "Stopped by the person"].iter().any(|t| line.contains(t)) {
                line.clear();
                assert!(from.read_line(&mut line).unwrap() > 0, "it ended without an answer");
            }
            (line, from)
        });
        (said, Mute { from: Box::new(from), to, end, waits })
    }

    /// It sends no more, and reads all there is to the end.
    pub fn rest(self) -> (String, Served) {
        let Mute { mut from, to, end, .. } = self;
        drop(to);
        let mut all = String::new();
        let all = soon("the end of what thirdhand says", move || from.read_to_string(&mut all).map(|_| all));
        (all.unwrap(), over(&end))
    }
}

pub fn stop(desk: &Desk) {
    let host = Arc::clone(&desk.host);
    assert!(soon("the stop", move || host.stop()));
    desk.host.go_on().unwrap();
}

/// Its call has come to the question, and there is no room for that to be written.
pub fn full(desk: &Desk, mute: Mute) -> Mute {
    let mut client = desk.friend();
    let call = a_call(&mut client);
    let fills = || assert!(mute.fill(2, || client.message("tools/list", json!({}))) > 0);
    asks_with_no_room(desk, || mute.send(call), fills);
    mute
}

/// A step, and then something the person is asked about.
pub fn a_call(client: &mut Client) -> (u64, String) {
    let steps = json!([{"do": "type", "target": "Full name", "text": "Ana"}, {"do": "click", "target": "Import", "risky": true}]);
    client.message("tools/call", json!({"name": "act", "arguments": {"app": "Form", "steps": steps}}))
}

/// Sends such a call, and fills the pipe while its first step is done.
pub fn asks_with_no_room(desk: &Desk, sends: impl FnOnce(), fills: impl FnOnce()) {
    let (step, begun) = (Duration::from_millis(1500), || desk.person.pace.begun.load(Ordering::SeqCst));
    desk.person.pace.slow.store(1500, Ordering::SeqCst);
    let before = begun();
    sends();
    until("the first step begins", || begun() > before);
    let began = Instant::now();
    fills();
    assert!(began.elapsed() < step, "the question can have come before the pipe was full");
    // The rest of the step, and the way to the question.
    pause(2000);
}

/// Another client gets at the app.
pub fn look(desk: &Desk) -> Value {
    let began = Instant::now();
    let look = desk.client().ask("tools/call", json!({"name": "look", "arguments": {"app": "Form"}}));
    assert!(read(&look).0 && began.elapsed() < Duration::from_secs(5), "{look}");
    look
}
