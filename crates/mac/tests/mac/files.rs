//! A file for a page through the window of macOS, in real browsers and behind someone else's app: what the person is
//! asked, and what the page got. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test files -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// The form has more than this test needs.
#[allow(dead_code)]
mod form;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Case, Guard, Question, Said, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use engine::{Call, Engine, Limits, Outcome};
use hands::{Action, Hands, LONGEST_CALL, Scope, Site, View};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};
use serde_json::{Value, json};

/// It says which files it got, and is as before then.
const PAGE: &str = r#"<!doctype html><title>Shop</title><p>Photos for the shop</p><input type=file id=f aria-label=Photo>
<script>f.onchange = async () => {
  const got = [...f.files].map(x => x.name + " " + x.size).join(", ");
  await fetch("/got?" + encodeURIComponent(got)); f.value = "";
}</script>"#;

/// The browser is known, and so is what its button does: only the file is asked about.
struct Person {
    yes: AtomicBool,
    asked: Mutex<Vec<String>>,
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        self.asked.lock().unwrap().push(question.what.clone());
        if self.yes.load(Ordering::Relaxed) { Said::Once } else { Said::No }
    }
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let apps = std::env::temp_dir().join(format!("thirdhand-files-{}", std::process::id()));
        std::fs::create_dir_all(&apps).unwrap();
        form::build(&apps);
        let failed = ["Google Chrome", "Safari"].into_iter().enumerate().filter(|(n, browser)| {
            let wrong = catch_unwind(AssertUnwindSafe(|| gives(browser, &apps, *n)))
                .unwrap_or_else(|_| vec!["it panicked".into()]);
            println!(
                "{} {browser}\n{}",
                if wrong.is_empty() { "ok    " } else { "FAILED" },
                wrong.join("\n")
            );
            !wrong.is_empty()
        });
        std::process::exit(i32::from(failed.count() > 0));
    });
    front::turn(main);
}

fn serve(got: &Arc<Mutex<Vec<String>>>) -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, got) = (at.local_addr().unwrap().port(), got.clone());
    let answer = move |mut to: TcpStream, got: &Mutex<Vec<String>>| {
        let mut asked = String::new();
        let _ = BufReader::new(&to).read_line(&mut asked);
        let file = asked.split_once("/got?").and_then(|(_, more)| more.split(' ').next());
        if let Some(file) = file {
            got.lock().unwrap().push(file.replace("%20", " ").replace("%2C", ","));
        }
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
        let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{PAGE}", PAGE.len());
    };
    std::thread::spawn(move || {
        for to in at.incoming().flatten() {
            let got = got.clone();
            std::thread::spawn(move || answer(to, &got));
        }
    });
    port
}

fn allows(id: &str, what: Option<What>, place: Where) -> Rule {
    let (control, exactly, until, times) = (None, None, None, None);
    Rule { id: id.into(), answer: Answer::Allow, what, place: Some(place), control, exactly, until, times }
}

/// One round in a browser.
struct Try {
    browser: &'static str,
    site: String,
    mac: Arc<Mac>,
    engine: Engine,
    person: Person,
    caller: Caller,
    got: Arc<Mutex<Vec<String>>>,
    theirs: u32,
    theirs_at: PathBuf,
    wrong: Vec<String>,
}

impl Try {
    fn check(&mut self, name: &str, right: bool, saw: &dyn std::fmt::Debug) {
        println!("       {} {name}", if right { "right" } else { "WRONG" });
        if !right {
            self.wrong.push(format!("{name}: {saw:?}"));
        }
        if form::front() != Some(self.theirs) {
            self.wrong.push(format!("{name}: {} is in front afterwards", form::in_front()));
            // So that what comes next is measured by itself.
            let _ = Command::new("open").arg(&self.theirs_at).status();
            std::thread::park_timeout(Duration::from_millis(800));
        }
    }

    fn act(&self, yes: bool, step: &Value) -> (Outcome, Vec<String>) {
        self.person.yes.store(yes, Ordering::Relaxed);
        self.person.asked.lock().unwrap().clear();
        let from = clock::now();
        let call = Call { caller: self.caller.clone(), person: &self.person, cancelled: &|| false };
        let out = self.engine.act(&call, self.browser, &json!([step]));
        println!("       {step}: {:?}, {:?}", clock::now().since(from), out.receipts);
        (out, self.person.asked.lock().unwrap().clone())
    }

    /// Reads until this is there.
    fn until<T>(&self, what: &str, find: impl Fn(&View) -> Option<T>) -> T {
        form::wait(what, || {
            let app = self.mac.find(self.browser)?;
            find(&self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).ok()?)
        })
    }

    /// The page's button. Safari tells what it shows, and not its label.
    fn button(&self) -> String {
        self.until("the button for a file", |v| {
            let is = |label: &str| label.contains("Photo:") || label == "no file selected";
            v.controls.iter().find(|c| c.role.acts() && is(&c.label)).map(|c| c.label.clone())
        })
    }

    /// The button that opens, once the window for files is there.
    fn open(&self) -> String {
        self.until("the window for files", |v| {
            let window = v.file_windows.first()?;
            println!("       the window: {:?}, asked by {:?}", window.files, window.page);
            v.controls.iter().find(|c| c.id == window.open).map(|c| c.label.clone())
        })
    }

    fn cancels(&self) {
        if self.mac.find(self.browser).is_some_and(|app| {
            let view = self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
            view.is_ok_and(|v| !v.file_windows.is_empty())
        }) {
            self.act(true, &json!({"do": "click", "target": "Cancel"}));
            self.until("the window for files gone", |v| v.file_windows.is_empty().then_some(()));
        }
    }

    /// What the page got since it was asked last, once it has had the time.
    fn came(&self) -> Vec<String> {
        let end = clock::now() + Duration::from_millis(1500);
        while self.got.lock().unwrap().is_empty() && clock::now() < end {
            std::thread::park_timeout(Duration::from_millis(50));
        }
        std::mem::take(&mut *self.got.lock().unwrap())
    }

    /// Whether they were asked once, about this file and the website.
    fn once(&self, asked: &[String], file: &Path) -> bool {
        asked.len() == 1 && asked[0].contains(&format!("the file “{}” on {}", file.display(), self.site))
    }
}

/// A folder of ours in one that the window's sidebar has.
fn folder(within: &str) -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let at = home.join(within).join(format!("made-up-{}", std::process::id()));
    std::fs::create_dir_all(at.join("real")).unwrap();
    std::fs::write(at.join("real/proof.txt"), "x").unwrap();
    std::fs::write(at.join("real/two words.txt"), "xxxxx").unwrap();
    let _ = std::os::unix::fs::symlink(at.join("real"), at.join("way"));
    at.canonicalize().unwrap()
}

fn gives(browser: &'static str, apps: &Path, n: usize) -> Vec<String> {
    let got = Arc::<Mutex<Vec<String>>>::default();
    let port = serve(&got);
    let mut open = Command::new("open");
    open.args(["-g", "-a", browser]);
    let address = format!("http://127.0.0.1:{port}/");
    if browser == "Safari" {
        open.arg(&address);
    } else {
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", apps.join("profile").display())).arg(&address);
    }
    assert!(open.status().unwrap().success());
    let form = form::open(apps, n);
    let mac = Arc::new(Mac::default());
    let kept = vec![
        allows("apps", None, Where::AnyApp),
        allows("sites", None, Where::AnySite),
        allows("unclear", Some(What::Unclear), Where::AnySite),
    ];
    let caller = Caller { kept, ..Caller::default() };
    let mut t = Try {
        browser,
        site: format!("127.0.0.1:{port}"),
        engine: Engine::new(mac.clone(), Limits::default()),
        mac,
        person: Person { yes: AtomicBool::new(false), asked: Mutex::default() },
        caller,
        got,
        theirs: form.theirs,
        theirs_at: apps.join("Someone.app"),
        wrong: Vec::new(),
    };
    let at = folder("Downloads");
    let (one, two) = (at.join("real/proof.txt"), at.join("real/two words.txt"));
    let choose = |target: &str, file: &Path| json!({"do": "choose", "target": target, "text": file});

    let button = t.button();
    let (out, asked) = t.act(false, &choose(&button, &one));
    let none = t.came();
    t.check("a no sends nothing", t.once(&asked, &one) && none.is_empty(), &(&asked, &none, &out.text));
    // The window is still there after a no, and its button takes a file as well.
    if t.mac.find(browser).is_some() && !out.receipts.is_empty() {
        let open = t.open();
        let (out, asked) = t.act(true, &choose(&open, &one));
        let came = t.came();
        let right = t.once(&asked, &one) && came == ["proof.txt 1"];
        t.check("a yes sends that file", right, &(&asked, &came, &out.text));
    }
    t.cancels();
    let (out, asked) = t.act(true, &choose(&t.button(), &at.join("way/two words.txt")));
    let came = t.came();
    let right = t.once(&asked, &two) && came == ["two words.txt 5"];
    t.check("a link is told by where it leads", right, &(&asked, &came, &out.text));
    t.cancels();
    let (out, asked) = t.act(true, &choose(&t.button(), &at.join("real/none.txt")));
    let came = t.came();
    t.check(
        "no such file, and nothing goes",
        asked.is_empty() && came.is_empty(),
        &(&asked, &came, &out.text),
    );
    t.cancels();
    by_hand(&mut t, &one);
    // As the person may have set it: pictures, a list and columns.
    for view in ["1", "2", "3"] {
        for name in ["NSNavPanelFileListModeForOpenMode2", "NSNavPanelFileLastListModeForOpenModeKey"] {
            let _ = Command::new("defaults").args(["write", "-g", name, "-int", view]).status();
        }
        let (out, asked) = t.act(true, &choose(&t.button(), &one));
        let came = t.came();
        let right = t.once(&asked, &one) && came == ["proof.txt 1"];
        t.check(&format!("with the window's view {view}"), right, &(&asked, &came, &out.text));
        t.cancels();
    }
    // Nothing in the sidebar leads there. Whatever comes of it, no other file goes.
    let far = folder("");
    let (out, asked) = t.act(true, &choose(&t.button(), &far.join("real/proof.txt")));
    let came = t.came();
    println!("       right in the home folder: {came:?}, {}", out.text.lines().next().unwrap_or_default());
    let right = came.is_empty() || t.once(&asked, &far.join("real/proof.txt"));
    t.check("a file that nothing in the sidebar leads to", right, &(&asked, &came, &out.text));
    t.cancels();
    by_its_path(&t, &far.join("real/proof.txt"));
    for made in [at, far] {
        let _ = std::fs::remove_dir_all(made);
    }
    t.wrong
}

/// Command, Shift and G, for this app or for whichever is in front.
fn key(code: u16, held: CGEventFlags, app: Option<i32>) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), held);
        match app {
            Some(app) => CGEvent::post_to_pid(app, event.as_deref()),
            None => CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref()),
        }
        std::thread::park_timeout(Duration::from_millis(20));
    }
}

/// Measured and not judged: whether the window's own field for a path comes, from behind and in front, how long that
/// takes, and which file is chosen after it. Nothing is opened.
fn by_its_path(t: &Try, file: &Path) {
    t.act(true, &json!({"do": "click", "target": t.button()}));
    t.open();
    let app = t.mac.find(t.browser).unwrap();
    let run = i32::try_from(app.run).unwrap();
    let read = || t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).unwrap_or_default();
    let fields = |v: &View| v.controls.iter().filter(|c| c.role.writes() && !c.in_page()).count();
    let within = |time: u64, so: &dyn Fn(&View) -> bool| {
        let from = clock::now();
        loop {
            let view = read();
            let past = clock::now().since(from);
            if so(&view) || past > Duration::from_millis(time) {
                return (so(&view), past, view);
            }
            std::thread::park_timeout(Duration::from_millis(20));
        }
    };
    let before = fields(&read());
    for to in [Some(run), None] {
        let how = if to.is_some() { "from behind" } else { "in front" };
        if to.is_none() {
            assert!(Command::new("open").args(["-a", t.browser]).status().unwrap().success());
            std::thread::park_timeout(Duration::from_millis(500));
            println!("       in front now: {}", form::in_front());
        }
        key(5, CGEventFlags::MaskCommand | CGEventFlags::MaskShift, to);
        let (came, past, view) = within(2000, &|v| fields(v) > before);
        println!("       the field for a path, {how}: {came} after {past:?}");
        if !came {
            continue;
        }
        view.controls.iter().filter(|c| !c.in_page()).for_each(|c| println!("       {}", c.line()));
        let field = view.controls.iter().find(|c| Some(c.id) == view.focus && c.role.writes());
        let Some(field) = field.or_else(|| view.controls.iter().rfind(|c| c.role.writes() && !c.in_page()))
        else {
            continue;
        };
        let table = Table::new(Caller::at(Level::Full), Vec::new());
        let action = Action::Write(field.clone(), file.display().to_string());
        let now = clock::now();
        let case =
            Case { app: app.clone(), action, view: &view, marked: false, stood: false, gone: &[], now };
        if let Verdict::Go(permit) = Guard::default().judge(&table, case, None) {
            println!("       written: {:?}", t.mac.act(permit, clock::now() + LONGEST_CALL));
        }
        key(36, CGEventFlags::empty(), to);
        let is = |v: &View| {
            v.file_windows
                .first()
                .and_then(|w| w.files.as_ref())
                .is_some_and(|f| *f == [file.display().to_string()])
        };
        let (right, past, view) = within(3000, &is);
        let files: Vec<_> = view.file_windows.iter().map(|w| &w.files).collect();
        println!("       chosen by its path, {how}: {right} after {past:?}, {files:?}");
        break;
    }
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(Duration::from_millis(800));
    t.cancels();
}

/// Without `choose`: a row is clicked, and then the button that opens, or Return.
fn by_hand(t: &mut Try, one: &Path) {
    t.act(true, &json!({"do": "click", "target": t.button()}));
    let open = t.open();
    // It comes up in the folder of the last file.
    let (out, _) = t.act(true, &json!({"do": "click", "target": "proof.txt"}));
    println!("{}", out.text.lines().map(|l| format!("       {l}\n")).collect::<String>());
    let (out, asked) = t.act(false, &json!({"do": "click", "target": open}));
    let came = t.came();
    t.check("a row and Open", t.once(&asked, one) && came.is_empty(), &(&asked, &came, &out.text));
    let (out, asked) = t.act(false, &json!({"do": "press", "target": "return"}));
    let came = t.came();
    // It may not get there at all from behind. If it does, it is asked about.
    let right = came.is_empty() && (out.failed || !asked.is_empty());
    t.check("Return sends nothing unasked", right, &(&asked, &came, &out.text));
    let (out, _) = t.act(true, &json!({"do": "type", "target": "proof.txt", "text": "renamed.txt"}));
    t.check("no file is renamed", one.is_file() && out.failed, &out.text);
    // One who may use this website alone sees the buttons, and none of the person's files.
    let kept = vec![allows("site", None, Where::Site(Site::Host(t.site.clone())))];
    let caller = Caller { kept, ..Caller::default() };
    let call = Call { caller, person: &t.person, cancelled: &|| false };
    let look = t.engine.look(&call, Some(t.browser), None, None).text;
    let told = ["proof.txt", "two words", "made-up"].iter().any(|name| look.contains(name));
    t.check("one website's agent sees no file", !told && look.contains("\"Cancel\""), &look);
    t.cancels();
}
