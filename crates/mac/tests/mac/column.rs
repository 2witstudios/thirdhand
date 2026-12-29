//! Trial: whether Safari can be read while a file is selected in column view in its window for choosing one. The person does all of it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[allow(dead_code)]
mod panel;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::{Action, Control, Hands, LONGEST_CALL, Scope};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use objc2_core_foundation::CFBoolean;
use objc2_core_graphics::CGEventFlags;

const PAGE: &str = "<!doctype html><title>Shop</title><p>Photos for the shop</p><input type=file aria-label=Photo onchange=\"fetch('/got/' + this.files[0].name)\">";
const FILE: &str = "made-up-proof.txt";
/// What the page got, as its own server heard it.
static GOT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
const PAUSE: Duration = Duration::from_secs(1);

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens a browser. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    assert!(panel::hosted(), "this opens a browser: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    for name in ["NSNavPanelFileListModeForOpenMode2", "NSNavPanelFileLastListModeForOpenModeKey"] {
        let _ = Command::new("defaults").args(["write", "-g", name, "-int", "1"]).status();
    }
    std::thread::spawn(|| {
        let shown = std::panic::catch_unwind(tries).unwrap_or(false);
        println!("{} Safari", if shown { "ok    " } else { "FAILED" });
        std::process::exit(i32::from(!shown));
    });
    front::turn(main);
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut to in at.incoming().flatten() {
            std::thread::spawn(move || {
                let mut asked = String::new();
                let _ = BufReader::new(&to).read_line(&mut asked);
                if let Some(got) = asked.strip_prefix("GET /got/") {
                    *GOT.lock().unwrap() = got.split(' ').next().unwrap().to_owned();
                }
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
                let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{PAGE}", PAGE.len());
            });
        }
    });
    port
}

fn photo(c: &Control) -> bool {
    let label = c.label.to_lowercase();
    c.in_page() && c.role.acts() && (label.contains("photo") || label.starts_with("no file"))
}

/// Reads for up to 12 s, and says after how long it went and what is told.
fn reads(mac: &Mac, when: &str) -> Option<hands::View> {
    let (from, mut tries, mut last) = (clock::now(), 0, String::new());
    while clock::now().since(from) < PAUSE * 12 {
        tries += 1;
        let app = mac.find("Safari").unwrap();
        match mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) {
            Ok(view) => {
                let page = view.controls.iter().filter(|c| c.in_page()).count();
                println!(
                    "       COLUMN {when}: READ after {:?} and {tries} tries, {} controls, {page} of them in the page",
                    clock::now().since(from),
                    view.controls.len()
                );
                return Some(view);
            }
            Err(why) => last = format!("{why:?}"),
        }
        std::thread::park_timeout(PAUSE / 20);
    }
    println!("       COLUMN {when}: CAN'T BE READ within 12 s, {tries} tries, last: {last}");
    None
}

/// Whether what this is about was there at all.
fn tries() -> bool {
    let _ = Command::new("open").args(["-a", "Safari", &format!("http://127.0.0.1:{}/", serve())]).status();
    let mac = Mac::default();
    let end = clock::now() + PAUSE * 20;
    let run = loop {
        if let Some(app) = mac.find("Safari") {
            break i32::try_from(app.run).unwrap();
        }
        assert!(clock::now() < end, "Safari isn't there");
        std::thread::park_timeout(PAUSE / 10);
    };
    let at = PathBuf::from(std::env::var("HOME").unwrap()).join("Downloads");
    std::fs::create_dir_all(&at).unwrap();
    let file = at.join(FILE);
    std::fs::write(&file, "x").unwrap();
    let (view, button) = loop {
        assert!(clock::now() < end + PAUSE * 10, "the page's button isn't there");
        let app = mac.find("Safari").unwrap();
        let read = mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
        if let Some((view, button)) =
            read.ok().and_then(|v| v.controls.iter().find(|c| photo(c)).cloned().map(|c| (v, c)))
        {
            break (view, button);
        }
        std::thread::park_timeout(PAUSE / 10);
    };
    let (app, now) = (mac.find("Safari").unwrap(), clock::now());
    let case =
        Case { app, action: Action::Press(button), view: &view, marked: false, stood: false, gone: &[], now };
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    println!("       the page's button: {:?}", mac.act(permit, clock::now() + LONGEST_CALL));
    let there = |what: &str, that: &str| panel::find(run, what, that, &["AXWebArea"]);
    let end = clock::now() + PAUSE * 10;
    while there("AXIdentifier", "open-panel").is_none() {
        assert!(clock::now() < end, "no window for files came");
        std::thread::park_timeout(PAUSE / 10);
    }
    std::thread::park_timeout(PAUSE);
    reads(&mac, "nothing selected yet");
    // Its own path goes there and selects it.
    panel::key(5, CGEventFlags::MaskCommand | CGEventFlags::MaskShift);
    std::thread::park_timeout(PAUSE * 2);
    panel::types(&file.display().to_string());
    std::thread::park_timeout(PAUSE * 2);
    panel::key(36, CGEventFlags::empty());
    std::thread::park_timeout(PAUSE * 2);
    // Asked past our hands.
    let column = there("AXRole", "AXBrowser").is_some();
    let ready = there("AXIdentifier", "OKButton").and_then(|b| panel::get(&b, "AXEnabled"));
    let ready = ready.and_then(|v| v.downcast::<CFBoolean>().ok()).is_some_and(|v| v.as_bool());
    let named = there("AXFilename", FILE).is_some();
    println!(
        "       column view {column}, the file is in sight {named}, the button that opens can be pressed {ready}"
    );
    reads(&mac, "a file selected, Safari in front");
    let _ = Command::new("open").args(["-a", "Finder"]).status();
    std::thread::park_timeout(PAUSE);
    reads(&mac, "a file selected, Finder in front");
    let still = there("AXIdentifier", "open-panel").is_some();
    let _ = Command::new("open").args(["-a", "Safari"]).status();
    std::thread::park_timeout(PAUSE);
    // Return: only a file that is selected comes to the page.
    panel::key(36, CGEventFlags::empty());
    std::thread::park_timeout(PAUSE * 2);
    let gone = there("AXIdentifier", "open-panel").is_none();
    let got = GOT.lock().unwrap().clone();
    println!(
        "       the window for files was there until then {still}, after Return it is gone {gone}, and the page got {got:?}"
    );
    reads(&mac, "the window closed");
    column && named && ready && still && gone && got == FILE
}
