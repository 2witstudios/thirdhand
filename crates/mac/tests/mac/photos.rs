//! The website of the test for files, a page that asks for one and tells what it got, and the file itself.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Rule, What, Where};

/// It says which files it got, and is as before then. When the test says so, its button is one for a whole folder or for a picture.
const PAGE: &str = r#"<!doctype html><title>Shop</title><p>Photos for the shop</p><input type=file id=f aria-label=Photo>
<script>f.onchange = async () => {
  const got = [...f.files].map(x => x.name + " " + x.size).join(", ");
  await fetch("/got?" + encodeURIComponent(got)); f.value = "";
}
let mode = "";
document.onselectionchange = () => {
  if (["menu", "light", "busy"].includes(mode) && getSelection().toString().length > 5) {
    getSelection().removeAllRanges(); fetch("/got?selected");
  }
};
const many = document.body.appendChild(document.createElement("div"));
setInterval(() => {
  const long = {light: 10, busy: 40}[mode];
  if (!long) return many.replaceChildren();
  const end = performance.now() + long;
  while (performance.now() < end) {
    many.replaceChildren(...Array.from({length: long}, (_, i) => {
      const b = document.createElement("button"); b.textContent = "b" + i + Math.random(); return b;
    }));
    many.offsetHeight;
  }
}, 100);
setInterval(async () => {
  const wants = await (await fetch("/wants")).text();
  mode = wants;
  f.webkitdirectory = wants == "folder"; f.accept = wants == "picture" ? "image/png" : "";
}, 300)</script>"#;

/// What it takes.
pub(crate) type Wants = Arc<Mutex<&'static str>>;

/// Serves it, and keeps what it got. `wants` is what it takes: "folder", "picture" or any file.
pub(crate) fn serve(got: &Arc<Mutex<Vec<String>>>, wants: &Wants) -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, got, wants) = (at.local_addr().unwrap().port(), got.clone(), wants.clone());
    let answer = move |mut to: TcpStream, got: &Mutex<Vec<String>>, wants: &str| {
        let mut asked = String::new();
        let _ = BufReader::new(&to).read_line(&mut asked);
        let file = asked.split_once("/got?").and_then(|(_, more)| more.split(' ').next());
        if let Some(file) = file {
            got.lock().unwrap().push(file.replace("%20", " ").replace("%2C", ","));
        }
        let says = if asked.contains("/wants") { wants.to_owned() } else { PAGE.to_owned() };
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
        let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{says}", says.len());
    };
    std::thread::spawn(move || {
        for to in at.incoming().flatten() {
            let (got, wants) = (got.clone(), *wants.lock().unwrap());
            std::thread::spawn(move || answer(to, &got, wants));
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

/// The browser is known, and so is what its button does: only the file is asked about.
pub(crate) struct Person {
    pub(crate) yes: AtomicBool,
    pub(crate) asked: Mutex<Vec<String>>,
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {question:?}");
        self.asked.lock().unwrap().push(question.what.clone());
        if self.yes.load(Ordering::Relaxed) { Said::Once } else { Said::No }
    }
}

pub(crate) fn allows(id: &str, what: Option<What>, place: Where) -> Rule {
    let (control, exactly, until, times) = (None, None, None, None);
    Rule { id: id.into(), answer: Answer::Allow, what, place: Some(place), control, exactly, until, times }
}
