//! The real `curl`, against a server on this machine: what arrives, and what a cut connection is called.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use app_store::programs::Programs;
use app_store::wire::{Body, Curl, Request, Sent, Wire};

use crate::bench::Desk;

/// Takes one request, answers with these bytes, and returns what it was sent.
fn server(answer: &'static str) -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/things?a=%5B1%5D", listener.local_addr().unwrap());
    let heard = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let (mut all, mut some) = (Vec::new(), [0; 4096]);
        loop {
            let n = stream.read(&mut some).unwrap();
            all.extend_from_slice(&some[..n]);
            let text = String::from_utf8_lossy(&all).into_owned();
            let Some((head, _)) = text.split_once("\r\n\r\n") else { continue };
            let length =
                head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok());
            if all.len() >= head.len() + 4 + length.unwrap_or(0) {
                break;
            }
        }
        stream.write_all(answer.as_bytes()).unwrap();
        all
    });
    (url, heard)
}

fn send(url: &str, method: &str, body: Body) -> Sent {
    send_from(&Desk::new().keeps(), url, method, body)
}

/// `keeps` is the tool's own folder.
fn send_from(keeps: &Path, url: &str, method: &str, body: Body) -> Sent {
    let headers = vec![("Authorization".to_owned(), "Bearer t.o-k_en".to_owned())];
    let request = Request { method: method.to_owned(), url: url.to_owned(), headers, body };
    Curl { programs: Programs::default(), keeps: Some(keeps.to_owned()) }.send(&request)
}

#[test]
fn a_body_arrives_as_it_was() {
    let (url, heard) = server("HTTP/1.1 201 Created\r\nContent-Length: 11\r\n\r\n{\"a\":\"\\n\"}\n");
    let text = r#"{"a":"\"quoted\" \\ back\nslash, ü, 100% @file"}"#;
    let Sent::Answered(answer) = send(&url, "POST", Body::Json(text.to_owned())) else { panic!("no answer") };
    assert_eq!((answer.status, answer.body.as_str()), (201, "{\"a\":\"\\n\"}\n"));
    let heard = String::from_utf8(heard.join().unwrap()).unwrap();
    assert!(heard.starts_with("POST /v1/things?a=%5B1%5D HTTP"), "{heard}");
    assert!(heard.contains("Authorization: Bearer t.o-k_en\r\n"), "{heard}");
    assert!(heard.ends_with(text), "{heard}");
}

#[test]
fn part_of_a_file_arrives_byte_for_byte() {
    let desk = Desk::new();
    let (file, bytes) = (desk.dir.join("film"), (0..=255).cycle().take(100_000).collect::<Vec<u8>>());
    fs::write(&file, &bytes).unwrap();
    let file = Arc::new(fs::File::open(file).unwrap());
    let (url, heard) = server("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
    let sent = send(&url, "PUT", Body::Part { file: Arc::clone(&file), offset: 1000, length: 70_000 });
    assert!(matches!(sent, Sent::Answered(a) if a.status == 200));
    assert!(heard.join().unwrap().ends_with(&bytes[1000..71_000]));
    let short = send(&url, "PUT", Body::Part { file, offset: 99_000, length: 2000 });
    assert!(matches!(short, Sent::NotSent(_)), "{short:?}");
}

/// Parts are cut in the tool's own folder. A link there, or in place of it, is never followed, and nothing stays.
#[cfg(unix)]
#[test]
fn a_link_planted_for_a_part_isnt_followed() {
    use std::os::unix::fs::{DirBuilderExt, symlink};
    let desk = Desk::new();
    let (film, theirs, keeps) = (desk.dir.join("film"), desk.dir.join("theirs"), desk.keeps());
    fs::write(&film, [7; 5000]).unwrap();
    fs::write(&theirs, "the person's").unwrap();
    let file = Arc::new(fs::File::open(&film).unwrap());
    let part = || Body::Part { file: Arc::clone(&file), offset: 0, length: 5000 };
    let (url, heard) = server("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
    assert!(matches!(send_from(&keeps, &url, "PUT", part()), Sent::Answered(_)));
    assert!(heard.join().unwrap().ends_with(&[7; 5000]));
    assert_eq!(fs::read_dir(&keeps).unwrap().count(), 0, "nothing stays");
    // Nothing listens at this address, so that only the reason tells whether it came as far as `curl`.
    let refused = |why: &str| {
        let sent = send_from(&keeps, "http://127.0.0.1:9/", "PUT", part());
        assert!(matches!(&sent, Sent::NotSent(said) if said.contains(why)), "{sent:?}");
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "the person's");
    };
    for n in 0..2000 {
        symlink(&theirs, keeps.join(format!("app-store-{}-{n}.part", std::process::id()))).unwrap();
    }
    refused("exists");
    // A folder of the person's alone, so that only the link is wrong with it.
    let elsewhere = desk.dir.join("elsewhere");
    fs::DirBuilder::new().mode(0o700).create(&elsewhere).unwrap();
    fs::remove_dir_all(&keeps).unwrap();
    symlink(&elsewhere, &keeps).unwrap();
    refused("something else than a folder");
}

#[test]
fn a_limit_says_how_long() {
    let (url, _heard) = server("HTTP/1.1 429 Too Many\r\nRetry-After: 7\r\nContent-Length: 0\r\n\r\n");
    let Sent::Answered(answer) = send(&url, "GET", Body::None) else { panic!("no answer") };
    assert_eq!((answer.status, answer.retry_after), (429, Some(7)));
}

#[test]
fn a_cut_connection_is_unknown_and_a_closed_door_is_not_sent() {
    for answer in ["", "HTTP/1.1 201 Created\r\nContent-Length: 50\r\n\r\n{\"data\":"] {
        let (url, _heard) = server(answer);
        let sent = send(&url, "POST", Body::Json("{}".to_owned()));
        assert!(matches!(sent, Sent::Unknown(_)), "{sent:?}");
    }
    // Nothing listens there. A port that was free a moment ago may be another test's by now.
    let sent = send("http://127.0.0.1:9/", "POST", Body::None);
    assert!(matches!(sent, Sent::NotSent(_)), "{sent:?}");
    assert!(matches!(send("http://example.com/", "GET", Body::None), Sent::NotSent(_)));
}

/// A `curl` that writes down how it was started and answers 401.
#[cfg(unix)]
fn planted(desk: &Desk) {
    use std::os::unix::fs::PermissionsExt;
    let curl = desk.dir.join("curl");
    let script = format!(
        "#!/bin/sh\nd=$(dirname \"$0\")\necho \"$@\" >> \"$d/args\"\n{} >> \"$d/env\"\ncat >> \"$d/told\"\nprintf '\\n401 '\n",
        crate::made_up::NAMES
    );
    fs::write(&curl, script).unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn curl_never_gets_the_key_and_shows_no_token() {
    let desk = Desk::new();
    planted(&desk);
    let ran = crate::program::with_stand_ins("compare", &desk.dir.join("brief.toml"))
        .env("ASC_KEY", asc::api::key())
        .env("DEMO_NAME", "reviewer-1")
        .env("DEMO_PASSWORD", "correct-horse")
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(4), "{ran:?}");
    let read = |name: &str| fs::read_to_string(desk.dir.join(name)).unwrap();
    // The token does go to curl, but where no other program can see it.
    assert_eq!(read("told").matches("Authorization: Bearer eyJ").count(), 2);
    let line = asc::api::key().lines().nth(1).unwrap().to_owned();
    for place in [read("args"), read("env"), format!("{ran:?}")] {
        for secret in ["eyJ", "correct-horse", "reviewer-1", "SECRET", &line] {
            assert!(!place.contains(secret), "{secret} in {place}");
        }
    }
    assert!(!read("told").contains(&line));
}

/// The program itself: whoever can put a file in a folder of the `PATH` would have the token otherwise.
#[cfg(unix)]
#[test]
fn a_planted_curl_is_never_started() {
    let desk = Desk::new();
    planted(&desk);
    let mut run = crate::made_up::command(env!("CARGO_BIN_EXE_app-store"), &desk.dir);
    run.args(["compare", desk.dir.join("brief.toml").to_str().unwrap()]).current_dir(&desk.dir);
    run.env("PATH", format!("{}:.:/usr/bin:/bin", desk.dir.display()));
    run.env("ASC_KEY", asc::api::key()).env("DEMO_NAME", "reviewer-1").env("DEMO_PASSWORD", "correct-horse");
    // The way out is this test, which sees the system's own ask for Apple, and gives it nothing.
    let way = TcpListener::bind("127.0.0.1:0").unwrap();
    crate::made_up::through(&mut run, way.local_addr().unwrap().port());
    way.set_nonblocking(true).unwrap();
    let mut tool = run.stdout(std::process::Stdio::null()).spawn().unwrap();
    let mut asked = None;
    for _ in 0..200 {
        asked = way.accept().ok();
        if asked.is_some() || desk.dir.join("told").exists() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(50));
    }
    tool.kill().unwrap();
    tool.wait().unwrap();
    assert!(!desk.dir.join("told").exists(), "the planted one was started");
    let (mut asked, _) = asked.expect("the system's own is started");
    asked.set_nonblocking(false).unwrap();
    let mut start = [0; 8];
    asked.read_exact(&mut start).unwrap();
    assert_eq!(&start, b"CONNECT ");
}
