//! A file for a page through the window of macOS, in real browsers and behind someone else's app: what the person is
//! asked, and what the page got. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test files -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// The form has more than this test needs.
#[allow(dead_code)]
mod form;
mod shop;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, What, Where, Whose};
use engine::view::{Control, Role};
use engine::{Call, Engine, Limits, Outcome};
use hands::{Hands, LONGEST_CALL, Scope, Site, View};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use serde_json::{Value, json};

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
    whole: Arc<AtomicBool>,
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
        if self.mac.find(self.browser).is_some_and(|app| {
            let view = self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
            view.is_ok_and(|v| !v.file_windows.is_empty())
        }) {
            self.act(true, &json!({"do": "click", "target": "Cancel"}));
            self.until("the window for files gone", |v| v.file_windows.is_empty().then_some(()));
        }
    }

    /// The button that opens: a no gives the page nothing, and a yes this file.
    fn hands_over(&mut self, open: &str, view: &str, file: &Path) {
        self.shows(&format!("{} {view}, before", self.browser), open);
        if self.shows(&format!("{} {view}, after 3 s", self.browser), open) {
            self.act(true, &json!({"do": "front"}));
            self.shows(&format!("{} {view}, once in front", self.browser), open);
            let _ = Command::new("open").arg(&self.theirs_at).status();
            std::thread::park_timeout(Duration::from_millis(800));
            self.shows(&format!("{} {view}, behind again", self.browser), open);
        }
        let open = json!({"do": "click", "target": open});
        let (out, asked) = self.act(false, &open);
        let none = self.came();
        let right = self.once(&asked, file) && none.is_empty();
        self.check(&format!("a no, {view}"), right, &(&asked, &none, &out.text));
        let (out, asked) = self.act(true, &open);
        let came = self.came();
        let right = self.once(&asked, file) && came == ["proof.txt 1"];
        self.check(&format!("a yes, {view}"), right, &(&asked, &came, &out.text));
    }

    /// Throwaway: what is in the window now, with a picture. Whether its button is off.
    fn shows(&self, when: &str, open: &str) -> bool {
        std::thread::park_timeout(Duration::from_secs(if when.contains("3 s") { 3 } else { 0 }));
        let app = self.mac.find(self.browser).unwrap();
        let Ok(v) = self.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) else { return true };
        println!("       == {when}: files {:?}", v.file_windows.iter().map(|w| &w.files).collect::<Vec<_>>());
        let mut off = false;
        for c in v.controls.iter().skip_while(|c| c.role != Role::Dialog || c.in_page()) {
            if c.selected || c.label == open || c.role == Role::Dialog {
                println!("       | {}{}", " ".repeat(c.depth.into()), c.line());
            }
            off |= c.label == open && c.disabled;
        }
        let name: String = when.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        let to = std::env::var("THIRDHAND_PICTURES").unwrap_or_else(|_| ".".into());
        let _ = Command::new("screencapture").args(["-x", &format!("{to}/{name}.png")]).status();
        off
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
    at.canonicalize().unwrap()
}

fn gives(browser: &'static str, apps: &Path, n: usize) -> Vec<String> {
    let got = Arc::<Mutex<Vec<String>>>::default();
    let whole = Arc::<AtomicBool>::default();
    let port = shop::serve(&got, &whole);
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
        engine: Engine::new(mac.clone(), Limits::default()),
        mac,
        person: Person { yes: AtomicBool::new(false), asked: Mutex::default() },
        caller,
        got,
        whole,
        theirs: form.theirs,
        theirs_at: apps.join("Someone.app"),
        wrong: Vec::new(),
    };
    let at = folder("Downloads");
    let made = at.file_name().unwrap().to_string_lossy().into_owned();
    let one = at.join("real/proof.txt");
    cold(&t);
    whose_sheet(&t);
    // `choose` has nowhere to put a path here yet, and says how it goes.
    let (out, asked) = t.act(true, &json!({"do": "choose", "target": t.button(), "text": one}));
    let came = t.came();
    let right = asked.is_empty() && came.is_empty() && out.text.contains("in its rows");
    t.check("choose says to click the rows", right, &(&asked, &came, &out.text));
    t.cancels();
    // As the person may have set it: columns, a list and pictures.
    for view in ["1", "2", "3"] {
        for name in ["NSNavPanelFileListModeForOpenMode2", "NSNavPanelFileLastListModeForOpenModeKey"] {
            let _ = Command::new("defaults").args(["write", "-g", name, "-int", view]).status();
        }
        let (open, name) = t.opens();
        println!("       it shows files in {name:?}");
        // Pictures show what is in a folder only once it is opened.
        if !name.contains("icon") {
            let mut asked = t.row("Downloads");
            asked.extend([made.as_str(), "real", "proof.txt"].iter().flat_map(|step| t.row(step)));
            let looks =
                asked.len() == 1 && asked[0].contains("look through your files to find one for the page");
            t.check(&format!("one question for looking around, {name}"), looks, &asked);
            t.hands_over(&open, &name, &one);
            t.cancels();
            t.opens();
        }
        // It comes up in the folder of the last file, whose name they see.
        let asked = t.row("proof.txt");
        t.check(&format!("none for a file that shows, {name}"), asked.is_empty(), &asked);
        t.hands_over(&open, &name, &one);
        t.cancels();
    }
    by_hand(&mut t, &one);
    a_folder(&mut t, &made);
    let _ = std::fs::remove_dir_all(at);
    t.wrong
}

/// Return, a file's name, and an agent that may use only this website.
fn by_hand(t: &mut Try, one: &Path) {
    t.opens();
    t.row("proof.txt");
    let (out, asked) = t.act(false, &json!({"do": "press", "target": "return"}));
    let came = t.came();
    // It may not get there at all from behind. If it does, it is asked about.
    let right = came.is_empty() && (out.failed || !asked.is_empty());
    t.check("Return sends nothing unasked", right, &(&asked, &came, &out.text));
    let (out, _) = t.act(true, &json!({"do": "type", "target": "proof.txt", "text": "renamed.txt"}));
    t.check("no file is renamed by text", one.is_file() && out.failed, &out.text);
    // Not by our hands, which refuse: as if the person had clicked into the name.
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    println!("       the cursor is in the name: {}", cursor_in(run, "proof.txt"));
    let texts = ["x", "return"].map(|key| t.act(true, &json!({"do": "press", "target": key})).0.text);
    t.check("no file is renamed by keys", one.is_file(), &texts);
    t.came();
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
    t.whole.store(true, Ordering::Relaxed);
    std::thread::park_timeout(Duration::from_secs(3));
    let (open, _) = t.opens();
    t.row("Downloads");
    t.row(made);
    let came = t.came();
    let there = t.open();
    t.check("a click on a folder gives the page nothing", came.is_empty() && open == there, &came);
    let (out, asked) = t.act(false, &json!({"do": "click", "target": open}));
    let came = t.came();
    let right = came.is_empty() && asked.len() == 1 && asked[0].contains("it can't be told which");
    t.check("a whole folder is asked about", right, &(&asked, &came, &out.text));
    t.cancels();
}

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};

fn get(el: &AXUIElement, what: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the name outlives the call, and the place is ours.
    let said = unsafe { el.copy_attribute_value(&CFString::from_str(what), NonNull::from(&mut out)) };
    // SAFETY: we own what a call named "copy" gives.
    let value = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) });
    value.filter(|_| said == AXError::Success)
}

fn text(el: &AXUIElement, what: &str) -> String {
    get(el, what).and_then(|t| t.downcast::<CFString>().ok()).map(|t| t.to_string()).unwrap_or_default()
}

/// Throwaway: how long after the press the window for files is there. macOS's service for it is ended before each but the first.
fn cold(t: &Try) {
    for n in 0..5 {
        if n > 0 {
            let _ = Command::new("pkill").args(["-f", "openAndSavePanelService"]).status();
            std::thread::park_timeout(Duration::from_secs(2));
        }
        let button = t.button();
        let from = clock::now();
        t.act(true, &json!({"do": "click", "target": button}));
        let (mut there, mut page) = (false, false);
        while !there && clock::now().since(from) < Duration::from_secs(45) {
            let app = t.mac.find(t.browser).unwrap();
            if let Ok(v) = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) {
                there = !v.file_windows.is_empty();
                page = v.file_windows.first().is_some_and(|w| w.page.is_some());
            }
            std::thread::park_timeout(Duration::from_millis(50));
        }
        println!(
            "       COLD {} {n}: there {there} after {:?}, its page known {page}",
            t.browser,
            clock::now().since(from)
        );
        t.cancels();
    }
}

/// Throwaway: which window the sheet says it is on, with one window and with another one in front of it.
fn whose_sheet(t: &Try) {
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let el = |of: &AXUIElement, what: &str| get(of, what).and_then(|w| w.downcast::<AXUIElement>().ok());
    let focused = || {
        el(&app, "AXFocusedWindow")
            .map(|w| (text(&w, "AXTitle"), text(&w, "AXRole"), text(&w, "AXIdentifier")))
    };
    for windows in ["one window", "another one in front of it"] {
        if windows != "one window" {
            println!(
                "       SHEET cmd+n: {}",
                t.act(true, &json!({"do": "press", "target": "cmd+n"})).0.text
            );
            std::thread::park_timeout(Duration::from_secs(3));
            let _ = Command::new("open").arg(&t.theirs_at).status();
            std::thread::park_timeout(Duration::from_secs(1));
        }
        println!("       SHEET {} {windows}, before: focused {:?}", t.browser, focused());
        t.act(true, &json!({"do": "click", "target": t.button()}));
        t.open();
        println!("       SHEET {} {windows}, open: focused {:?}", t.browser, focused());
        let mut left = vec![(app.clone(), 0)];
        while let Some((at, depth)) = left.pop() {
            if text(&at, "AXIdentifier") == "open-panel" {
                for what in ["AXParent", "AXWindow", "AXTopLevelUIElement"] {
                    let is = el(&at, what).map(|w| (text(&w, "AXTitle"), text(&w, "AXRole")));
                    println!(
                        "       SHEET {} {windows}: a {} says {what} {is:?}",
                        t.browser,
                        text(&at, "AXRole")
                    );
                }
            }
            let inside = get(&at, "AXChildren").and_then(|all| all.downcast::<CFArray>().ok());
            if let Some(all) = inside.filter(|_| depth < 4) {
                // SAFETY: what is inside an element are elements.
                let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
                left.extend(all.iter().map(|el| (el, depth + 1)));
            }
        }
        t.cancels();
    }
    // The other one goes again.
    println!("       SHEET cmd+w: {}", t.act(true, &json!({"do": "press", "target": "cmd+w"})).0.text);
    std::thread::park_timeout(Duration::from_secs(1));
    println!("       SHEET after: focused {:?}", focused());
}

/// Puts the cursor into this name in a window for files.
fn cursor_in(run: i32, name: &str) -> bool {
    // SAFETY: any number will do.
    let mut left = vec![(unsafe { AXUIElement::new_application(run) }, 0)];
    while let Some((el, depth)) = left.pop() {
        let file = get(&el, "AXFilename").and_then(|f| f.downcast::<CFString>().ok());
        if file.is_some_and(|file| file.to_string() == name) {
            // SAFETY: the cursor is a yes or a no.
            let done =
                unsafe { el.set_attribute_value(&CFString::from_str("AXFocused"), CFBoolean::new(true)) };
            return done == AXError::Success;
        }
        let inside = get(&el, "AXChildren").and_then(|all| all.downcast::<CFArray>().ok());
        if let Some(all) = inside.filter(|_| depth < 20) {
            // SAFETY: what is inside an element are elements.
            let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
            left.extend(all.iter().map(|el| (el, depth + 1)));
        }
    }
    false
}
