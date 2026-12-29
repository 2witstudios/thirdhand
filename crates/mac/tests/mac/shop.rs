//! The page of the test: its button is another one each time it was hidden, and it says what happens to it.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Duration;

use mac_hands::clock;

const PAGE: &str = "<!doctype html><title>Shop</title><button id=b>Buy 100</button><script>
let n = 100, slow = 0;
const say = what => fetch('/said ' + what);
document.addEventListener('visibilitychange', async () => {
  if (document.hidden) {
    slow = +await (await fetch('/slow')).text();
    n++; b.textContent = 'Buy ' + n; say('changed ' + n);
  } else {
    say('seen');
    const end = performance.now() + slow;
    while (performance.now() < end);
    say('free');
  }
});
b.onclick = () => say('pressed ' + n + ' ' + b.textContent.split(' ')[1]);
</script>";

/// What the page said, in order.
pub(crate) static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// For how long its script is busy once it is seen again, in ms.
pub(crate) static SLOW: AtomicU64 = AtomicU64::new(0);

pub(crate) fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut to in at.incoming().flatten() {
            std::thread::spawn(move || {
                let mut asked = String::new();
                let _ = BufReader::new(&to).read_line(&mut asked);
                if let Some((_, what)) = asked.split_once("/said%20") {
                    let what = what.split(" HTTP").next().unwrap_or_default().replace("%20", " ");
                    SAID.lock().unwrap().push(what);
                }
                let slow = SLOW.load(SeqCst).to_string();
                let text = match () {
                    () if asked.contains("/slow") => slow.as_str(),
                    () if asked.contains("/other") => "<!doctype html><title>Other</title>",
                    () => PAGE,
                };
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
                let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
            });
        }
    });
    port
}

pub(crate) fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// What it said last that begins like this, from this many on.
pub(crate) fn said(from: usize, start: &str, most: u64) -> Option<String> {
    let end = clock::now() + Duration::from_millis(most);
    loop {
        let all = SAID.lock().unwrap();
        if let Some(line) = all[from..].iter().rfind(|l| l.starts_with(start)) {
            return Some(line.clone());
        }
        drop(all);
        if clock::now() >= end {
            return None;
        }
        pause(5);
    }
}

pub(crate) fn mark() -> usize {
    SAID.lock().unwrap().len()
}

pub(crate) fn number(line: &str) -> u64 {
    line.split(' ').nth(1).unwrap().parse().unwrap()
}
