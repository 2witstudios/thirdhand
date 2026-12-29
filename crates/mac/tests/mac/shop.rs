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

/// Left and come back to, it is as the browser kept it, and becomes another at once. Busy for as long as its address says, or for 500 ms and
/// 2 s in turns.
const KEPT: &str =
    "<!doctype html><title>Kept</title><button id=b>Buy 500</button><button id=l>Leave it</button><script>
let n = 500;
const say = what => fetch('/said ' + what);
addEventListener('pageshow', e => {
  if (!e.persisted) { say('fresh'); return; }
  n++; b.textContent = 'Buy ' + n; say('changed ' + n);
  const end = performance.now() + (+location.search.slice(1) || (n % 4 < 2 ? 500 : 2000));
  while (performance.now() < end);
  say('free');
});
b.onclick = () => say('pressed ' + n + ' ' + b.textContent.split(' ')[1]);
l.onclick = () => { location.href = '/away'; };
</script>";
const AWAY: &str = "<!doctype html><title>Away</title><button onclick='history.back()'>Return</button>
<button id=n>Nothing</button><button id=o>On</button><button id=u>Unread</button><script>
addEventListener('pageshow', () => fetch('/said away'));
n.onclick = () => fetch('/said nothing');
o.onclick = () => { location.href = '/kept'; };
u.onclick = () => { location.href = '/kept?2500'; };
</script>";
const OFTEN: &str = "<!doctype html><title>Often</title><button>Buy 900</button><script>
setInterval(() => { const end = performance.now() + 1500; while (performance.now() < end); }, 4000);
</script>";
/// Leads to another like it, and that one to the next.
const PLAIN: &str = "<!doctype html><title>Plain</title><h1 id=h></h1><a id=a>Next</a><script>
const n = +location.search.slice(1);
h.textContent = 'Page ' + n;
a.href = '/plain?' + (n + 1);
</script>";
/// The same, and each is on another website than the last: to a browser these two names are two.
const ACROSS: &str = "<!doctype html><title>Across</title><h1 id=h></h1><a id=a>Next</a><script>
const n = +location.search.slice(1), other = location.hostname == 'localhost' ? '127.0.0.1' : 'localhost';
h.textContent = 'Site ' + n + ' on ' + location.hostname;
a.href = 'http://' + other + ':' + location.port + '/across?' + (n + 1);
</script>";
/// Has the browser make the next page ready before anybody goes there.
const BEFORE: &str = "<!doctype html><title>Before</title><button id=g>Go on</button><script>
const next = '/ahead?' + location.search.slice(1) + '&' + Math.random(), rules = document.createElement('script');
rules.type = 'speculationrules';
rules.textContent = JSON.stringify({ prerender: [{ urls: [next], eagerness: 'immediate' }] });
document.head.append(rules);
g.onclick = () => { location.href = next; };
</script>";
const AHEAD: &str = "<!doctype html><title>Ahead</title><button id=b>Buy 700</button><script>
let n = 700;
const say = what => fetch('/said ' + what);
if (document.prerendering) {
  say('readied');
  document.addEventListener('prerenderingchange', () => {
    n++; b.textContent = 'Buy ' + n; say('changed ' + n);
    const end = performance.now() + parseInt(location.search.slice(1));
    while (performance.now() < end);
    say('free');
  });
}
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
                    () if asked.contains(" /kept") => KEPT,
                    () if asked.contains(" /away") => AWAY,
                    () if asked.contains(" /often") => OFTEN,
                    () if asked.contains(" /plain") => PLAIN,
                    () if asked.contains(" /across") => ACROSS,
                    () if asked.contains(" /before") => BEFORE,
                    () if asked.contains(" /ahead") => AHEAD,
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
