//! A file for a page through the window of macOS, in real browsers and behind someone else's app: what the person is
//! asked, and what the page got. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test files -- --ignored`.
#![allow(dead_code, unused_imports, unused_mut, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod beside;
// The form has more than this test needs.
#[allow(dead_code)]
mod form;
mod nowhere;
mod over;
#[allow(dead_code)]
mod panel;
mod photos;
mod timed;
mod window;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level, What, Where, Whose};
use engine::table::Table;
use engine::view::{Control, Role};
use engine::{Call, Engine, Limits, Outcome};
use hands::{Action, Answer, Chord, Hands, LONGEST_CALL, MenuItem, Scope, Site, Trouble, View};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use photos::{Person, allows};
use serde_json::{Value, json};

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
        over::build(&apps);
        let failed = ["Safari", "Google Chrome"].into_iter().enumerate().filter(|(n, browser)| {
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

type Row<'a> = &'a dyn Fn(&mut Try);

/// One round in a browser.
struct Try {
    browser: &'static str,
    site: String,
    mac: Arc<Mac>,
    engine: Engine,
    person: Person,
    caller: Caller,
    got: Arc<Mutex<Vec<String>>>,
    wants: photos::Wants,
    theirs: u32,
    theirs_at: PathBuf,
    wrong: Vec<String>,
    /// Each key that is to go nowhere, and who refused it, if the cursor was where it was to be.
    tested: Vec<(String, &'static str)>,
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

    /// A row that is red, or that doesn't get to its end, keeps none of the others from being gone through. What it leaves behind can
    /// make the next one red too, so the first counts.
    fn goes_through(&mut self, name: &str, row: Row<'_>) {
        let before = self.wrong.len();
        if catch_unwind(AssertUnwindSafe(|| row(self))).is_err() {
            self.wrong.push(format!("{name}: it panicked"));
            if let Some(app) = self.mac.find(self.browser) {
                window::aside(app.run as i32);
            }
            println!("       the window for files is gone: {}", beside::closes(self));
            *self.wants.lock().unwrap() = "";
            let _ = Command::new("open").arg(&self.theirs_at).status();
            std::thread::park_timeout(Duration::from_secs(2));
            self.came();
        }
        let ok = self.wrong.len() == before;
        println!("       {}, row {name}: {}", self.browser, if ok { "ok" } else { "RED" });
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

    /// Reads until this is there, and tells what is there instead if it doesn't come.
    fn until<T>(&self, what: &str, find: impl Fn(&View) -> Option<T>) -> T {
        let end = clock::now() + Duration::from_secs(20);
        loop {
            let app = self.mac.find(self.browser).unwrap();
            let read = self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
            if let Some(found) = read.as_ref().ok().and_then(&find) {
                return found;
            }
            if clock::now() > end {
                let all = read.map(|v| v.controls.iter().map(Control::line).collect::<Vec<_>>());
                panic!("not within 20 s: {what}; {all:?}; in front: {}", form::in_front());
            }
            std::thread::park_timeout(Duration::from_millis(20));
        }
    }

    /// The page's button. Safari tells what it shows, and not its label. It can take its time to load a page.
    fn button(&self) -> String {
        self.until("the button for a file", |v| {
            let is = |label: &str| label.contains("Photo:") || label.to_lowercase().starts_with("no file");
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

    /// Clicks the row of this name once it is there, and tells what they were asked.
    fn row(&self, name: &str) -> Vec<String> {
        let (is, more) = (format!("row \"{name}\""), format!("row \"{name} · "));
        let target = form::wait(name, || {
            let call = Call { caller: self.caller.clone(), person: &self.person, cancelled: &|| false };
            let look = self.engine.look(&call, Some(self.browser), None, None).text;
            let line = look.lines().find(|l| l.contains(&is) || l.contains(&more))?;
            Some(line.trim().strip_prefix('[')?.split(']').next()?.to_owned())
        });
        let (out, asked) = self.act(true, &json!({"do": "click", "target": target}));
        if out.failed {
            println!("{}", out.text);
        }
        asked
    }

    /// Opens the window, and tells how its button is called and how it shows files.
    fn opens(&self) -> (String, String) {
        self.act(true, &json!({"do": "click", "target": self.button()}));
        let open = self.open();
        let view = self.until("how it shows files", |v| {
            let mut inside = v.controls.iter().skip_while(|c| c.role != Role::Dialog || c.in_page());
            inside.find(|c| c.role == Role::MenuButton).map(|c| c.label.clone())
        });
        (open, view)
    }

    fn cancels(&self) {
        if self.until("whether a window for files is there", |v| Some(!v.file_windows.is_empty())) {
            self.act(true, &json!({"do": "click", "target": "Cancel"}));
            self.until("the window for files gone", |v| v.file_windows.is_empty().then_some(()));
        }
    }

    /// The button that opens: a no gives the page nothing, and a yes this file.
    fn hands_over(&mut self, open: &str, view: &str, file: &Path) {
        let open = json!({"do": "click", "target": open});
        let (out, asked) = self.act(false, &open);
        let none = self.came();
        let right = self.once(&asked, file) && none.is_empty();
        self.check(&format!("a no, {view}"), right, &(&asked, &none, &out.text));
        let run = i32::try_from(self.mac.find(self.browser).unwrap().run).unwrap();
        let times = window::Times::of(run);
        let (out, asked) = self.act(true, &open);
        times.tell(&out.borrowed);
        let came = self.came();
        // Safari's button stays disabled until it has been in front, and one lending has to do.
        let lent = out.borrowed.len() <= usize::from(self.browser == "Safari");
        let right = self.once(&asked, file) && came == ["proof.txt 1"] && lent;
        self.check(&format!("a yes, {view}"), right, &(&asked, &came, &out.borrowed, &out.text));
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

fn gives(browser: &'static str, apps: &Path, n: usize) -> Vec<String> {
    let got = Arc::<Mutex<Vec<String>>>::default();
    let wants = photos::Wants::default();
    let port = photos::serve(&got, &wants);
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
    // Who can be told from others has to ask only once.
    let caller = Caller { agent: Some(Whose::Agent("tests".into(), "one".into())), ..caller };
    let mut t = Try {
        browser,
        site: format!("127.0.0.1:{port}"),
        engine: Engine::new(Arc::new(timed::Timed(mac.clone())), Limits::default()),
        mac,
        person: Person { yes: AtomicBool::new(false), asked: Mutex::default() },
        caller,
        got,
        wants,
        theirs: form.theirs,
        theirs_at: apps.join("Someone.app"),
        wrong: Vec::new(),
        tested: Vec::new(),
    };
    let at = photos::folder("Downloads");
    let made = at.file_name().unwrap().to_string_lossy().into_owned();
    let one = at.join("real/proof.txt");
    // Started behind the others, Chrome comes in front by itself once it is up (run 52385798209).
    t.button();
    std::thread::park_timeout(Duration::from_secs(2));
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(Duration::from_millis(800));
    assert_eq!(form::front(), Some(t.theirs), "before anything is done, {}", form::in_front());
    // The first one of all takes macOS longer.
    t.opens();
    t.cancels();
    let (one, made) = (&*one, &*made);
    let short = Duration::from_millis(300);
    let rows: [(&str, Row<'_>); 19] = [
        ("choose", &|t| chooses(t, one)),
        // As the person may have set it: pictures, columns and a list.
        ("pictures", &|t| beside::pictures(t)),
        ("columns", &|t| by_rows(t, "1", made, one)),
        ("list", &|t| by_rows(t, "2", made, one)),
        ("unread", &|t| beside::unread(t)),
        ("quick", &|t| beside::quick(t, one)),
        ("as told", &|t| beside::as_told(t, one)),
        ("by hand", &|t| by_hand(t, one)),
        ("a folder", &|t| a_folder(t, made)),
        ("not that kind", &|t| not_that_kind(t)),
        // With the page's window alone, and at the end with those that the rows between bring: whether they cost the time.
        ("a menu item, one window", &|t| nowhere::an_item_does_what_it_says(t, &["menu"])),
        ("another window, young", &|t| beside::another_window(t, one, short)),
        ("another window", &|t| beside::another_window(t, one, Duration::from_secs(4))),
        ("their window", &|t| beside::their_window(t)),
        ("covered", &|t| over::covered(t, one)),
        ("names", &|t| nowhere::names(t, one)),
        ("keys that open", &|t| nowhere::keys_that_open(t, one)),
        ("their own", &|t| nowhere::their_own(t)),
        ("a menu item", &|t| nowhere::an_item_does_what_it_says(t, &["menu", "light", "busy"])),
    ];
    // Those that nothing else needs are left out; the rest stay in their order.
    let out = ["pictures", "unread", "quick", "as told", "by hand", "a folder", "not that kind", "a menu item, one window", "a menu item"];
    let some = rows.iter().filter(|(name, _)| !out.contains(name));
    some.for_each(|(name, row)| t.goes_through(name, row));
    let _ = std::fs::remove_dir_all(at);
    for by in ["refused by the hands", "refused by the guard", "not tested"] {
        let all: Vec<&String> = t.tested.iter().filter(|(_, who)| *who == by).map(|(key, _)| key).collect();
        println!("       {browser}: {} of {} keys {by}: {all:?}", all.len(), t.tested.len());
    }
    t.wrong
}

/// `choose` has nowhere to put a path here yet, and says how it goes.
fn chooses(t: &mut Try, one: &Path) {
    let (out, asked) = t.act(true, &json!({"do": "choose", "target": t.button(), "text": one}));
    let came = t.came();
    let right = asked.is_empty() && came.is_empty() && out.text.contains("by its rows");
    t.check("choose says to click the rows", right, &(&asked, &came, &out.text));
    t.cancels();
}

/// A file three folders deep, and then once more where it already shows.
fn by_rows(t: &mut Try, view: &str, made: &str, one: &Path) {
    beside::shows(view);
    let (open, name) = t.opens();
    println!("       it shows files in {name:?}");
    let mut asked = t.row("Downloads");
    asked.extend([made, "real", "proof.txt"].iter().flat_map(|step| t.row(step)));
    let looks = asked.len() == 1 && asked[0].contains("look through your files to find one for the page");
    t.check(&format!("one question for looking around, {name}"), looks, &asked);
    t.hands_over(&open, &name, one);
    t.cancels();
    t.opens();
    // It comes up in the folder of the last file, whose name they see.
    let asked = t.row("proof.txt");
    t.check(&format!("none for a file that shows, {name}"), asked.is_empty(), &asked);
    t.hands_over(&open, &name, one);
    t.cancels();
}

/// Return, a file's name, and an agent that may use only this website.
fn by_hand(t: &mut Try, one: &Path) {
    t.opens();
    t.row("proof.txt");
    let (out, asked) = t.act(true, &json!({"do": "press", "target": "return"}));
    let came = t.came();
    // Which file it would give, and to whom, could be told to nobody.
    let right = came.is_empty() && out.failed && asked.is_empty();
    t.check("Return sends nothing, and nobody is asked", right, &(&asked, &came, &out.text));
    let (out, _) = t.act(true, &json!({"do": "type", "target": "proof.txt", "text": "renamed.txt"}));
    t.check("no file is renamed by text", one.is_file() && out.failed, &out.text);
    t.cancels();
    t.opens();
    // One who may use this website alone sees the buttons, and none of the person's files.
    let kept = vec![allows("site", None, Where::Site(Site::Host(t.site.clone())))];
    let caller = Caller { kept, ..Caller::default() };
    let call = Call { caller, person: &t.person, cancelled: &|| false };
    let look = t.engine.look(&call, Some(t.browser), None, None).text;
    let told = ["proof.txt", "made-up"].iter().any(|name| look.contains(name));
    t.check("one website's agent sees no file", !told && look.contains("\"Cancel\""), &look);
    t.cancels();
}

/// Where a whole folder is chosen, opening one would give it to the page. A click only selects it.
fn a_folder(t: &mut Try, made: &str) {
    *t.wants.lock().unwrap() = "folder";
    std::thread::park_timeout(Duration::from_secs(3));
    let (open, _) = t.opens();
    t.row("Downloads");
    t.row(made);
    let came = t.came();
    let there = t.open();
    t.check("a click on a folder gives the page nothing", came.is_empty() && open == there, &came);
    let (out, asked) = t.act(false, &json!({"do": "click", "target": open}));
    let came = t.came();
    // Safari's button stays disabled from behind, and the front is lent only for files that are known.
    let says = out.text.contains("a whole folder can't be given from here");
    let theirs = t.browser == "Safari" && asked.is_empty() && says;
    let told = asked.len() == 1 && asked[0].contains("it can't be told which");
    let right = came.is_empty() && out.borrowed.is_empty() && (told || theirs);
    t.check("a whole folder is asked about", right, &(&asked, &came, &out.text));
    t.cancels();
}

/// The page takes pictures alone, so the button has to stay disabled, however often the front is asked for.
fn not_that_kind(t: &mut Try) {
    *t.wants.lock().unwrap() = "picture";
    std::thread::park_timeout(Duration::from_secs(3));
    let (open, _) = t.opens();
    t.row("proof.txt");
    let (out, asked) = t.act(true, &json!({"do": "click", "target": open}));
    let came = t.came();
    let right = came.is_empty() && out.failed && out.borrowed.len() <= 1;
    t.check("no file that the page doesn't take", right, &(&asked, &came, &out.borrowed, &out.text));
    t.cancels();
}
