//! Serves the pages on this computer only. Each connection has a thread, and one thread has the store.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{sleep, spawn};
use std::time::Duration;

use serde_json::Value;

use crate::site::Site;

/// The largest body a page may send: a few big screenshots.
const LARGEST: usize = 40 << 20;
/// Stands for a request whose body wasn't taken.
const TOO_LARGE: &str = "too large";
const PAGE: &str = include_str!("../page/index.html");
/// The page's own files. Its scripts are in order.
const FILES: [(&str, &str, &str); 8] = [
    ("site.css", "text/css", include_str!("../page/site.css")),
    ("core.js", "text/javascript", include_str!("../page/core.js")),
    ("apps.js", "text/javascript", include_str!("../page/apps.js")),
    ("version.js", "text/javascript", include_str!("../page/version.js")),
    ("answers.js", "text/javascript", include_str!("../page/answers.js")),
    ("review.js", "text/javascript", include_str!("../page/review.js")),
    ("account.js", "text/javascript", include_str!("../page/account.js")),
    ("aside.html", "text/html", include_str!("../page/aside.html")),
];

struct Asked {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    body: Vec<u8>,
    answer: Sender<(u16, Value)>,
}

/// Answers until the process ends. What a page asks for comes `late`, as on the real site.
pub fn serve(site: &Site, listener: TcpListener, late: Duration) {
    let (to, asked): (Sender<Asked>, Receiver<Asked>) = channel();
    spawn(move || {
        for stream in listener.incoming().flatten() {
            let to = to.clone();
            // A browser that goes away in the middle is no reason to stop.
            spawn(move || drop(one(stream, &to, late)));
        }
    });
    for one in asked {
        if one.path == "/log" {
            if let Ok(row @ Value::Object(_)) = serde_json::from_slice(&one.body) {
                site.note(row);
            }
            let _ = one.answer.send((200, Value::Null));
            continue;
        }
        if one.method == TOO_LARGE {
            let why = vec![("file".to_owned(), "This file is too large".to_owned())];
            let by = one.query.iter().find(|q| q.0 == "by").map_or("", |q| q.1.as_str());
            let _ = one.answer.send((413, site.refused(&one.path, &Value::Null, why, by)));
            continue;
        }
        let _ = one.answer.send(site.answer(&one.method, &one.path, &one.query, &one.body));
    }
}

/// A place to listen, on this computer only. Port 0 is any that is free.
pub fn listen(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
}

fn one(mut stream: TcpStream, to: &Sender<Asked>, late: Duration) -> std::io::Result<()> {
    // A browser opens connections ahead and sends nothing on them.
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (Some(method), Some(address)) = (words.next(), words.next()) else { return Ok(()) };
    let (method, address) = (method.to_owned(), address.to_owned());
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let Some((name, value)) = header.trim().split_once(':') else { break };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().unwrap_or(usize::MAX);
        }
    }
    let mut body = Vec::new();
    let method = if length > LARGEST {
        // Read to the end all the same: a browser listens only then.
        std::io::copy(&mut reader.by_ref().take(length as u64), &mut std::io::sink())?;
        TOO_LARGE.to_owned()
    } else {
        body.resize(length, 0);
        reader.read_exact(&mut body)?;
        method
    };
    let (path, query) = address.split_once('?').unwrap_or((&address, ""));
    if method == "GET" && !["/at/", "/practice/"].iter().any(|p| path.starts_with(p)) {
        let file = FILES.iter().find(|f| path.strip_prefix("/page/") == Some(f.0));
        return match file {
            Some((_, kind, text)) => send(&mut stream, 200, kind, text.as_bytes()),
            None if path.starts_with("/page/") || path == "/favicon.ico" => {
                send(&mut stream, 404, "text/plain", b"")
            }
            None => send(&mut stream, 200, "text/html", PAGE.as_bytes()),
        };
    }
    if !path.starts_with("/practice/") && path != "/log" {
        sleep(late);
    }
    let query = query.split('&').filter_map(|q| q.split_once('='));
    let query = query.map(|(n, v)| (n.to_owned(), plain(v))).collect();
    let (answer, answered) = channel();
    let asked = Asked { method, path: path.to_owned(), query, body, answer };
    let done = to.send(asked).ok().and_then(|()| answered.recv().ok());
    let (status, value) = done.unwrap_or((500, Value::Null));
    send(&mut stream, status, "application/json", value.to_string().as_bytes())
}

fn send(stream: &mut TcpStream, status: u16, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} .\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

/// Undoes the escapes of an address.
fn plain(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let hex = text.get(at + 1..at + 3).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 2;
            }
            (b'+', _) => out.push(b' '),
            (byte, _) => out.push(byte),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
