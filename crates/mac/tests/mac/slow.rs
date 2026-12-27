//! A page that comes slowly: nothing for a second, then half of it, the rest two seconds later, and a picture two more.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use hands::{App, Hands, LONGEST_CALL, Scope, View};
use mac_hands::{Mac, clock};

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

fn answer(mut to: TcpStream) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    if !asked.contains("/slow") {
        pause(5000);
        let _ = write!(to, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n";
    // Browsers show nothing of the first few hundred letters until more come.
    let much = "<!-- waiting -->".repeat(500);
    pause(1000);
    let _ = write!(
        to,
        "{head}<!doctype html><title>Slow</title><button>First</button><img src=/late alt=Late>{much}"
    );
    pause(2000);
    let _ = write!(to, "<button>Last</button>");
}

/// Reads it over and over from before it is asked for. As long as its end is missing the view has to say so.
pub(crate) fn loads(mac: &Mac, app: &App, show: impl FnOnce(&str)) {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(|| answer(to))))
    });
    let from = clock::now();
    show(&format!("http://127.0.0.1:{port}/slow"));
    let (mut last, mut wrong, mut known) = (String::new(), Vec::new(), false);
    let ours = format!("127.0.0.1:{port}");
    while clock::now().since(from) < Duration::from_secs(12) {
        let read = mac.read(app, Scope::Whole, clock::now() + LONGEST_CALL);
        let now = match &read {
            Ok(view) => {
                let has = |name: &str| view.controls.iter().any(|c| c.label == name);
                if has("First") && !has("Last") && !view.loading {
                    wrong.push(clock::now().since(from));
                }
                // Before the browser has the address, no page is to come, and it says so rightly.
                let asked = view.controls.iter().any(|c| !c.place.is_page() && c.value.contains(&ours));
                known |= asked;
                if asked && state(view, &ours) == "no page" && !view.loading {
                    wrong.push(clock::now().since(from));
                }
                format!("{}, {}", state(view, &ours), if view.loading { "loading" } else { "done" })
            }
            Err(why) => format!("{why:?}"),
        };
        if now != last {
            println!("       after {:>5} ms: {now}", clock::now().since(from).as_millis());
            last = now;
        }
        pause(10);
    }
    assert!(known, "the browser never showed the address, so nothing was tested");
    assert!(wrong.is_empty(), "none or half of it was passed off as the whole page: {wrong:?}");
    assert_eq!(last, "First Last, done");
}

/// What there is of the page, or whose page there is instead.
fn state(view: &View, ours: &str) -> String {
    let mut pages: Vec<String> = view.controls.iter().filter_map(|c| c.place.told()).collect();
    pages.dedup();
    if !pages.iter().any(|p| p.contains(ours)) {
        return if pages.is_empty() { "no page".into() } else { "another page".into() };
    }
    let there: Vec<_> =
        ["First", "Last"].into_iter().filter(|n| view.controls.iter().any(|c| c.label == *n)).collect();
    if there.is_empty() { "nothing of it".into() } else { there.join(" ") }
}
