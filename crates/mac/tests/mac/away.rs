//! What works from behind while the display sleeps and while the screen is locked: the form, Chrome and Safari, each step 10 times. It
//! locks the screen for good, so it is the last thing that a hosted machine does.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

mod after;
mod behind;
mod busy;
mod dark;
mod form;
mod links;
mod old;
mod wake;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits, Outcome};
use form::Form;
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGEvent, CGMainDisplayID, CGSessionCopyCurrentDictionary};
use serde_json::{Value, json};

const TIMES: usize = 10;

unsafe extern "C" {
    fn CGDisplayIsAsleep(display: u32) -> u32;
}

/// What it did reaches the server by itself, whatever the browser shows of it.
const PAGE: &str = r#"<!doctype html><title>Away</title><button id=b>Plain</button> <button id=n>Count 0</button>
<label>Field <input id=f></label>
<label>Size <select id=s><option>Small<option>Medium<option>Large</select></label>
<div role=tablist><div role=tab tabindex=0 id=t aria-selected=false>Tab</div></div>
<a href="/next">Next</a>
<script>
const heard = what => fetch("/heard/" + encodeURIComponent(what));
let count = 0;
b.onclick = () => { heard("Plain"); n.textContent = "Count " + ++count; };
f.oninput = () => heard("Field=" + f.value);
s.onchange = () => heard("Size=" + s.value);
t.onclick = e => heard("Tab " + e.isTrusted);
</script>"#;
const NEXT: &str = r#"<!doctype html><title>Next page</title><p>Arrived</p><a href="/">Go home</a><script>fetch("/heard/Arrived")</script>"#;

struct Nobody;

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::No
    }
}

fn call() -> Call<'static> {
    Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false }
}

type Heard = Arc<Mutex<Vec<String>>>;

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and locks the screen. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this locks the screen: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let ok = std::panic::catch_unwind(all).is_ok();
        println!("{} away", if ok { "ok    " } else { "FAILED" });
        std::process::exit(i32::from(!ok));
    });
    front::turn(main);
}

fn serve(heard: Heard) -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for to in at.incoming().flatten() {
            let heard = heard.clone();
            std::thread::spawn(move || answer(to, &heard));
        }
    });
    port
}

fn answer(mut to: TcpStream, heard: &Heard) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    let path = asked.split(' ').nth(1).unwrap_or_default();
    if let Some(who) = path.strip_prefix("/events?") {
        return old::listens(who, to);
    }
    let linked;
    let text = if path.starts_with("/old") {
        old::PAGE
    } else if path.starts_with("/wake") {
        wake::PAGE
    } else if path.starts_with("/link") {
        linked = links::page(path);
        &linked
    } else if let Some(what) = path.strip_prefix("/heard/") {
        heard.lock().unwrap().push(what.replace("%20", " ").replace("%3D", "="));
        ""
    } else if path.starts_with("/next") {
        NEXT
    } else {
        PAGE
    };
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
}

fn asleep() -> bool {
    // SAFETY: a number goes in and one comes out.
    unsafe { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
}

/// What the system says of the screen now.
fn state() -> String {
    let said = CGSessionCopyCurrentDictionary();
    // SAFETY: it is a dictionary with names for keys, as its documentation says.
    let said: Option<CFRetained<CFDictionary<CFString, CFType>>> =
        said.map(|s| unsafe { CFRetained::cast_unchecked(s) });
    let locked = said.map(|s| s.get(&CFString::from_static_str("CGSSessionScreenIsLocked")).is_some());
    // SAFETY: a number goes in and one comes out.
    let asleep = unsafe { CGDisplayIsAsleep(CGMainDisplayID()) } != 0;
    format!("locked {locked:?}, display asleep {asleep}, {}", form::in_front().replace('\n', " "))
}

fn sh(what: &str) {
    let out = Command::new("sh").args(["-c", what]).output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    println!("       {what}: {} {}", out.status, said.trim());
}

/// One kind of step: how often it was done in fact, how often the answer said so, the times, and what else the answer said.
#[derive(Default)]
struct Row {
    tried: usize,
    done: usize,
    said: usize,
    lent: usize,
    took: Vec<u128>,
    words: BTreeMap<String, usize>,
}

struct Trial {
    engine: Engine,
    /// What a step left otherwise than it was.
    left: Vec<String>,
    rows: Vec<(String, Row)>,
}

impl Trial {
    fn row(&mut self, name: &str) -> &mut Row {
        if !self.rows.iter().any(|(n, _)| n == name) {
            self.rows.push((name.to_owned(), Row::default()));
        }
        &mut self.rows.iter_mut().find(|(n, _)| n == name).unwrap().1
    }

    fn note(&mut self, name: &str, from: engine::hands::Moment, out: &Outcome, done: bool) {
        let took = clock::now().since(from).as_millis();
        let row = self.row(name);
        row.tried += 1;
        row.done += usize::from(done);
        row.said += usize::from(!out.failed);
        row.lent += out.borrowed.len();
        row.took.push(took);
        let words = match out.receipts.last() {
            Some(r) => format!("{r:?}"),
            None => out.text.chars().take(200).collect(),
        };
        // Times and numbers differ each time.
        let words = words.split("at: ").next().unwrap().to_owned();
        *row.words.entry(words).or_default() += 1;
    }

    fn look(&mut self, name: &str, app: &str, has: &str) -> bool {
        let from = clock::now();
        let out = self.engine.look(&call(), Some(app), None, None);
        let there = !out.failed && out.text.contains(has);
        self.note(name, from, &out, there);
        there
    }

    /// The step, and whether what it does was heard within 2 s of the answer.
    fn act(&mut self, name: &str, app: &str, step: &Value, heard: &dyn Fn() -> bool) {
        let (front, hand) = (form::front(), pointer());
        let from = clock::now();
        let mut out = self.engine.act(&call(), app, &json!([step]));
        let took = clock::now();
        let end = took + Duration::from_secs(2);
        while !heard() && clock::now() < end {
            pause(5);
        }
        let done = heard();
        if form::front() != front {
            self.left.push(format!("{name}: {} is in front afterwards", form::in_front().replace('\n', " ")));
        }
        if pointer() != hand {
            self.left.push(format!("{name}: the pointer has moved"));
        }
        out.began.clear();
        let waited = clock::now().since(took).as_millis();
        self.note(name, from, &out, done);
        if waited > 0 {
            *self.row(name).took.last_mut().unwrap() -= waited;
        }
    }

    fn table(&mut self, state: &str) {
        println!("== {state}");
        let left = std::mem::take(&mut self.left);
        println!(
            "RESULT left otherwise: {} times {:?}",
            left.len(),
            left.iter().take(12).collect::<Vec<_>>()
        );
        for (name, mut row) in std::mem::take(&mut self.rows) {
            row.took.sort_unstable();
            println!(
                "RESULT {name}: done {}/{}, said done {}, lent {}, ms {} ({} to {})",
                row.done,
                row.tried,
                row.said,
                row.lent,
                row.took[row.took.len() / 2],
                row.took[0],
                row.took[row.took.len() - 1]
            );
            for (words, n) in row.words {
                println!("         {n}x {words}");
            }
        }
    }
}

fn form_steps(t: &mut Trial, form: &Form, round: usize) {
    if !t.look("form: read", "Contract", "Before") {
        return;
    }
    let from = form.told().len();
    let new = |line: String| move || form.told().iter().skip(from).any(|l| *l == line);
    let on = |a: &'static str, b: &'static str| if round.is_multiple_of(2) { a } else { b };
    t.act("form: press a button", "Contract", &json!({"do": "click", "target": "Go"}), &new("Go".into()));
    let news = || form.told().iter().skip(from).any(|l| l.starts_with("News="));
    t.act("form: tick a box", "Contract", &json!({"do": "click", "target": "News"}), &news);
    let name = format!("Ada{}", clock::now().since(engine::hands::Moment::default()).as_millis());
    let typed = new(format!("Name={name}"));
    t.act("form: type", "Contract", &json!({"do": "type", "target": "Name", "text": name}), &typed);
    let plan = on("Team", "Free");
    let step = json!({"do": "choose", "target": "Plan", "text": plan});
    t.act("form: choose in a list", "Contract", &step, &new(format!("Plan={plan}")));
    let step = json!({"do": "menu", "target": "File > Export > As text"});
    t.act("form: menu command", "Contract", &step, &new("Export".into()));
    let step = json!({"do": "press", "target": "cmd+s"});
    t.act("form: key", "Contract", &step, &new("Save".into()));
    // A step that opens a sheet: does the call come back, and can the sheet be read and closed from behind?
    t.act(
        "form: open a sheet",
        "Contract",
        &json!({"do": "menu", "target": "File > Ask"}),
        &new("Ask".into()),
    );
    t.look("form: read the sheet", "Contract", "Keep it?");
    t.act(
        "form: close the sheet",
        "Contract",
        &json!({"do": "click", "target": "Keep"}),
        &new("Keep".into()),
    );
    t.act("form: come to the front", "Contract", &json!({"do": "front"}), &|| true);
}

fn pointer() -> (i64, i64) {
    let at = CGEvent::location(CGEvent::new(None).as_deref());
    (at.x as i64, at.y as i64)
}

fn swift_steps(t: &mut Trial, book: &Path, round: usize) {
    let told = || -> Vec<String> {
        std::fs::read_to_string(book).unwrap_or_default().lines().map(str::to_owned).collect()
    };
    if !t.look("SwiftUI: read", "Swifty", "Go") {
        return;
    }
    let from = told().len();
    let new = |start: String| move || told().iter().skip(from).any(|l| l.starts_with(&start));
    let mut act = |what: &str, step: Value, start: String| {
        t.act(&format!("SwiftUI: {what}"), "Swifty", &step, &new(start))
    };
    act("press a button", json!({"do": "click", "target": "Go"}), "Go".into());
    act("tick a box", json!({"do": "click", "target": "News"}), "News=".into());
    let name = format!("Ada{from}");
    act("type", json!({"do": "type", "target": "Name", "text": name}), format!("Name={name}"));
    let plan = if round.is_multiple_of(2) { "Team" } else { "Free" };
    act("choose in a list", json!({"do": "choose", "target": "Plan", "text": plan}), format!("Plan={plan}"));
    act("menu command", json!({"do": "menu", "target": "Things > Save"}), "Save".into());
}

fn page_steps(t: &mut Trial, browser: &str, heard: &Heard, round: usize) {
    let named = |what: &str| format!("{browser}: {what}");
    if !t.look(&named("read"), browser, "Plain") {
        return;
    }
    let from = heard.lock().unwrap().len();
    let new = |line: String| {
        let heard = heard.clone();
        move || heard.lock().unwrap().iter().skip(from).any(|l| *l == line)
    };
    let mut act = |what: &str, step: Value, line: String| t.act(&named(what), browser, &step, &new(line));
    act("press a button", json!({"do": "click", "target": "Plain"}), "Plain".into());
    let text = format!("Ada{round}x{from}");
    act("type", json!({"do": "type", "target": "Field", "text": text}), format!("Field={text}"));
    let size = if round.is_multiple_of(2) { "Large" } else { "Medium" };
    act("choose in a list", json!({"do": "choose", "target": "Size", "text": size}), format!("Size={size}"));
    act("a real click", json!({"do": "click", "target": "Tab"}), "Tab true".into());
    act("follow a link", json!({"do": "click", "target": "Next"}), "Arrived".into());
    let end = clock::now() + Duration::from_secs(3);
    let mut there = false;
    while !there && clock::now() < end {
        there = !t.engine.look(&call(), Some(browser), None, None).text.contains("Plain");
    }
    t.look(&named("read the new page"), browser, "Arrived");
    let back = json!({"do": "click", "target": "Go home"});
    t.engine.act(&call(), browser, &json!([back]));
    let end = clock::now() + Duration::from_secs(5);
    while clock::now() < end && !t.engine.look(&call(), Some(browser), None, None).text.contains("Plain") {
        pause(50);
    }
}

fn pid(name: &str) -> u32 {
    let out = Command::new("pgrep").args(["-x", name]).output().unwrap().stdout;
    String::from_utf8_lossy(&out).lines().next().and_then(|l| l.parse().ok()).unwrap_or_default()
}

/// What macOS itself gives of an app, without a line of ours in between: the error, or what kind of things.
fn raw(name: &str, pid: u32) {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    let get = |el: &AXUIElement, what: &'static str| {
        let mut out: *const CFType = std::ptr::null();
        // SAFETY: `out` is ours to write to, and what it is given belongs to us.
        unsafe {
            let error = el.copy_attribute_value(&CFString::from_static_str(what), NonNull::from(&mut out));
            NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)).ok_or(error)
        }
    };
    let role = |el: &AXUIElement| match get(el, "AXRole") {
        Ok(v) => v.downcast_ref::<CFString>().map_or("no text".to_owned(), |s| s.to_string()),
        Err(error) => format!("{error:?}"),
    };
    for what in ["AXRole", "AXWindows", "AXChildren", "AXFocusedWindow", "AXMainWindow", "AXMenuBar"] {
        let said = match get(&app, what) {
            Err(error) => format!("{error:?}"),
            Ok(v) if v.downcast_ref::<AXUIElement>().is_some() => role(v.downcast_ref().unwrap()),
            Ok(v) if v.downcast_ref::<CFString>().is_some() => role(&app),
            Ok(v) => {
                let all: CFRetained<CFArray> = v.downcast().unwrap();
                // SAFETY: Accessibility gives a list of elements for these.
                let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
                format!("{:?}", all.iter().map(|el| role(&el)).collect::<Vec<_>>())
            }
        };
        println!("RESULT raw {name} {what}: {said}");
    }
}

/// thirdhand takes no pictures. This says only whether macOS would give one: how large the file is, as one colour packs to very little.
fn pictures(folder: &Path, windows: &[(&str, u32)]) {
    let file = folder.join("picture.png");
    let take = |what: &str, how: &[String]| {
        let _ = std::fs::remove_file(&file);
        let from = clock::now();
        let out =
            Command::new("screencapture").args(["-x", "-t", "png"]).args(how).arg(&file).output().unwrap();
        let size = std::fs::metadata(&file).map(|m| m.len()).ok();
        let took = clock::now().since(from);
        let said = String::from_utf8_lossy(&out.stderr);
        println!("RESULT picture of {what}: {size:?} bytes, {took:.0?}, {}", said.trim());
    };
    take("the screen", &[]);
    for (name, pid) in windows {
        match form::lying().into_iter().find(|w| w.1 == *pid) {
            Some((id, _)) => take(name, &[format!("-l{id}")]),
            None => println!("RESULT picture of {name}: no window on the screen"),
        }
    }
    let _ = std::fs::remove_file(&file);
}

/// An app that isn't running yet.
fn starts(t: &mut Trial) {
    let _ = Command::new("pkill").args(["-x", "Calculator"]).status();
    pause(1500);
    let from = clock::now();
    let out = t.engine.look(&call(), Some("Calculator"), None, None);
    pause(1500);
    let runs = Command::new("pgrep").args(["-x", "Calculator"]).output().unwrap().status.success();
    println!(
        "RESULT start an app: runs {runs}, {:.0?}, {}",
        clock::now().since(from),
        out.text.replace('\n', " / ")
    );
}

fn everything(t: &mut Trial, what: &str, form: &Form, heard: &Heard, folder: &Path) {
    println!("\n==== {what}: {}", state());
    for round in 0..TIMES {
        form_steps(t, form, round);
        swift_steps(t, &folder.join("swifty.txt"), round);
        for browser in ["Electron", "Google Chrome", "Safari"] {
            page_steps(t, browser, heard, round);
        }
        if round == 0 {
            println!("       after one round: {}", state());
        }
    }
    let state = state();
    t.table(&format!("{what}: {state}"));
    starts(t);
    raw("the form", form.run);
    raw("Finder", pid("Finder"));
    raw("Safari", pid("Safari"));
    pictures(folder, &[("the form's window", form.run), ("the window in front", form.theirs)]);
    // macOS asks about pictures in a window of its own, and nothing could come in front in the next round.
    let _ = Command::new("pkill").args(["-x", "UserNotificationCenter"]).status();
    pause(1500);
    println!("       after the pictures: {}", self::state());
}

fn lock() {
    let source = "import ctypes; print(ctypes.CDLL('/System/Library/PrivateFrameworks/login.framework/login').SACLockScreenImmediate())";
    sh(&format!("/usr/bin/python3 -c \"{source}\""));
}

/// Chrome, an app made with Electron, and Safari, each with the page that writes down what happens to it.
fn wakes() {
    let folder = std::env::temp_dir().join(format!("thirdhand-wake-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let heard = Heard::default();
    let port = serve(heard.clone());
    let address = |who: &str| format!("http://127.0.0.1:{port}/wake?who={who}");
    let mut chrome = Command::new("open");
    chrome.args([
        "-g",
        "-a",
        "Google Chrome",
        "-n",
        "--args",
        "--no-first-run",
        "--no-default-browser-check",
    ]);
    chrome.arg(format!("--user-data-dir={}", folder.join("profile").display())).arg(address("Chrome"));
    assert!(chrome.status().unwrap().success());
    // Built from Chromium's main branch: what Chrome will be some weeks from now.
    let mut next = Command::new("open");
    next.args(["-g", "-n", &std::env::var("CHROMIUM").unwrap(), "--args", "--no-first-run"]);
    next.args(["--no-default-browser-check", "--use-mock-keychain"]);
    next.arg(format!("--user-data-dir={}", folder.join("next").display())).arg(address("Chromium"));
    assert!(next.status().unwrap().success());
    electron(&folder, &address("Electron"));
    assert!(
        Command::new("open").args(["-g", "-a", "Safari", &address("Safari")]).status().unwrap().success()
    );
    pause(8000);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let mut t = Trial { engine, left: Vec::new(), rows: Vec::new() };
    let browsers = ["Google Chrome", "Chromium", "Electron", "Safari"];
    for browser in browsers {
        form::wait(browser, || {
            t.engine.look(&call(), Some(browser), None, None).text.contains("Now 0").then_some(())
        });
    }
    wake::all(&mut t, &heard, &folder, &browsers);
}

/// Both browsers with the page that changes by itself.
fn pages() {
    let folder = std::env::temp_dir().join(format!("thirdhand-old-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let heard = Heard::default();
    let port = serve(heard.clone());
    let address = |who: &str| format!("http://127.0.0.1:{port}/old?who={who}");
    let mut chrome = Command::new("open");
    chrome.args([
        "-g",
        "-a",
        "Google Chrome",
        "-n",
        "--args",
        "--no-first-run",
        "--no-default-browser-check",
    ]);
    chrome.arg(format!("--user-data-dir={}", folder.join("profile").display())).arg(address("Chrome"));
    assert!(chrome.status().unwrap().success());
    assert!(
        Command::new("open").args(["-g", "-a", "Safari", &address("Safari")]).status().unwrap().success()
    );
    pause(8000);
    let form = form::open(&folder, 0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let mut t = Trial { engine, left: Vec::new(), rows: Vec::new() };
    for browser in ["Google Chrome", "Safari"] {
        form::wait(browser, || {
            t.engine.look(&call(), Some(browser), None, None).text.contains("Now 0").then_some(())
        });
    }
    old::all(&mut t, form, &heard, &folder, port);
}

/// An app made with Electron that shows this page.
fn electron(folder: &Path, address: &str) {
    let app = std::env::var("ELECTRON").unwrap();
    let main = folder.join("electron");
    std::fs::create_dir_all(&main).unwrap();
    std::fs::write(main.join("package.json"), r#"{"name":"away","version":"1.0.0","main":"main.js"}"#)
        .unwrap();
    let code = "const {app, BrowserWindow} = require('electron'); app.whenReady().then(() => new BrowserWindow({width: 700, height: 500, show: false}).loadURL(process.argv.at(-1)).then(() => BrowserWindow.getAllWindows()[0].showInactive()));";
    std::fs::write(main.join("main.js"), code).unwrap();
    assert!(
        Command::new("open")
            .args(["-g", "-a", &app, "--args"])
            .arg(&main)
            .arg(address)
            .status()
            .unwrap()
            .success()
    );
}

fn all() {
    if std::env::var("THIRDHAND_TRIAL").is_ok_and(|t| t == "old") {
        return pages();
    }
    if std::env::var("THIRDHAND_TRIAL").is_ok_and(|t| t == "wake") {
        return wakes();
    }
    let folder = std::env::temp_dir().join(format!("thirdhand-away-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let heard = Heard::default();
    let address = format!("http://127.0.0.1:{}/", serve(heard.clone()));
    let mut chrome = Command::new("open");
    chrome.args([
        "-g",
        "-a",
        "Google Chrome",
        "-n",
        "--args",
        "--no-first-run",
        "--no-default-browser-check",
    ]);
    chrome.arg(format!("--user-data-dir={}", folder.join("profile").display())).arg(&address);
    assert!(chrome.status().unwrap().success());
    let swifty = folder.join("swifty");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/swifty.swift");
    let how = ["-parse-as-library", "-swift-version", "5", source, "-o"];
    assert!(Command::new("swiftc").args(how).arg(&swifty).status().unwrap().success());
    form::bundle(&folder, &swifty, "Swifty");
    let mut open = Command::new("open");
    open.arg("-g").arg(folder.join("Swifty.app")).arg("--args").arg(folder.join("swifty.txt"));
    assert!(open.status().unwrap().success());
    electron(&folder, &address);
    assert!(Command::new("open").args(["-g", "-a", "Safari", &address]).status().unwrap().success());
    pause(8000);
    let form = form::open(&folder, 0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let mut t = Trial { engine, left: Vec::new(), rows: Vec::new() };
    for browser in ["Electron", "Google Chrome", "Safari"] {
        form::wait(browser, || {
            t.engine.look(&call(), Some(browser), None, None).text.contains("Plain").then_some(())
        });
    }
    sh(
        "pmset -g; pmset -g assertions | head -20; ioreg -r -k AppleClamshellState -d 1 | grep -i clamshell || echo no lid",
    );
    let kept = behind::keep(&form);
    println!("RESULT the label is kept: {}", kept.is_some());
    behind::changes(&t.engine, &form, "awake", kept.as_ref());
    let words = folder.join("words.txt");
    std::fs::write(&words, "Some plain words").unwrap();
    assert!(Command::new("open").args(["-g", "-a", "TextEdit"]).arg(&words).status().unwrap().success());
    assert!(Command::new("open").args(["-g", "-a", "System Settings"]).status().unwrap().success());
    pause(5000);
    let others = ["TextEdit", "System Settings", "Electron", "Finder"].map(|name| (name, pid(name)));
    behind::others(&t.engine, "awake", &others);
    let button = behind::button(&form, "Go");
    behind::press(&form, "awake", button.as_ref());
    everything(&mut t, "awake", &form, &heard, &folder);

    sh("pmset displaysleepnow");
    pause(4000);
    behind::others(&t.engine, "display asleep", &others);
    behind::press(&form, "display asleep", button.as_ref());
    everything(&mut t, "display asleep", &form, &heard, &folder);

    let told = form.told().len();
    let mut wake = Command::new("caffeinate").args(["-u", "-t", "2"]).spawn().unwrap();
    behind::again(&t.engine, "the display wakes", clock::now());
    wake.wait().unwrap();
    println!("RESULT done late, once it was awake: {:?}", form.told().split_off(told));
    pause(2000);
    // The display goes off while the question is open, and the yes comes then. Once it is awake the step is tried again.
    let first = || {
        sh("pmset displaysleepnow");
        pause(4000);
        println!("       when the yes comes: {}", state());
    };
    behind::asked(&t.engine, &form, "a yes after the display went off", &first);
    let told = form.told().len();
    let mut wake = Command::new("caffeinate").args(["-u", "-t", "2"]).spawn().unwrap();
    behind::again(&t.engine, "the display wakes after that yes", clock::now());
    wake.wait().unwrap();
    println!("RESULT done late, once it was awake: {:?}", form.told().split_off(told));
    behind::asked(&t.engine, &form, "the same step once it is awake", &|| ());
    pause(2000);
    println!("       woken: {}; theirs was {}", state(), form.theirs);
    // The lock comes while the question is open, and the yes only then. The form's text changes meanwhile too.
    let kept = behind::keep(&form);
    let first = || {
        lock();
        pause(4000);
        form.tell("value Changed behind the lock");
        pause(1000);
        println!("       when the yes comes: {}", state());
    };
    behind::asked(&t.engine, &form, "a yes after the lock came", &first);
    behind::others(&t.engine, "locked", &others);
    behind::press(&form, "locked", button.as_ref());
    behind::changes(&t.engine, &form, "locked", kept.as_ref());
    everything(&mut t, "locked", &form, &heard, &folder);

    sh("pmset displaysleepnow");
    pause(4000);
    everything(&mut t, "locked and display asleep", &form, &heard, &folder);
    pause(60_000);
    everything(&mut t, "the same a minute later", &form, &heard, &folder);
}
