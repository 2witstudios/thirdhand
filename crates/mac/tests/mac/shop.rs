//! The website of the test for files, a page that asks for one and tells what it got, and the file itself.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// It says which files it got, and is as before then. When the test says so, its button is one for a whole folder.
const PAGE: &str = r#"<!doctype html><title>Shop</title><p>Photos for the shop</p><input type=file id=f aria-label=Photo>
<script>f.onchange = async () => {
  const got = [...f.files].map(x => x.name + " " + x.size).join(", ");
  await fetch("/got?" + encodeURIComponent(got)); f.value = "";
}
setInterval(async () => { f.webkitdirectory = await (await fetch("/whole")).text() == "true"; }, 300)</script>"#;

/// Serves it, and keeps what it got. `whole` is whether it wants a whole folder.
pub(crate) fn serve(got: &Arc<Mutex<Vec<String>>>, whole: &Arc<AtomicBool>) -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, got, whole) = (at.local_addr().unwrap().port(), got.clone(), whole.clone());
    let answer = move |mut to: TcpStream, got: &Mutex<Vec<String>>, whole: bool| {
        let mut asked = String::new();
        let _ = BufReader::new(&to).read_line(&mut asked);
        let file = asked.split_once("/got?").and_then(|(_, more)| more.split(' ').next());
        if let Some(file) = file {
            got.lock().unwrap().push(file.replace("%20", " ").replace("%2C", ","));
        }
        let says = if asked.contains("/whole") { whole.to_string() } else { PAGE.to_owned() };
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
        let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{says}", says.len());
    };
    std::thread::spawn(move || {
        for to in at.incoming().flatten() {
            let (got, whole) = (got.clone(), whole.load(Ordering::Relaxed));
            std::thread::spawn(move || answer(to, &got, whole));
        }
    });
    port
}

/// A folder of ours in one that the window's sidebar has.
pub(crate) fn folder(within: &str) -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let at = home.join(within).join(format!("made-up-{}", std::process::id()));
    std::fs::create_dir_all(at.join("real")).unwrap();
    std::fs::write(at.join("real/proof.txt"), "x").unwrap();
    at.canonicalize().unwrap()
}
