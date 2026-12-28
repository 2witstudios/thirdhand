//! For a trial only: the person leaves the cursor in the browser's address bar, with letters of theirs in it, and the agent works in
//! the page. Where does each key land? By what the page and the bar hold afterwards. And whether one of the agent's keys can land in the
//! person's own app, with a browser that is idle and with one that hangs. Each line begins with BAR.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;
mod half;
mod placed;
mod who;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFRetained, CFString, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};
use serde_json::{Value, json};

const PAGE: &str = r#"<!doctype html><title>Bar</title><input aria-label=Unused><textarea aria-label=Mine style="position:fixed;left:0;top:100px;width:95%;height:160px"></textarea>
<iframe title=Frame style="position:fixed;left:0;top:275px" width=300 height=80 src="http://localhost:PORT/frame"></iframe><script>WHO='page';TELL</script>"#;
const FRAME: &str =
    "<!doctype html><title>Frame</title><input aria-label=Framed><script>WHO='frame';TELL</script>";
const TELL: &str = r#"let n=0;function tell(s){new Image().src='/told?'+encodeURIComponent(WHO+' '+s)+'&'+(++n)}
addEventListener('keydown',e=>tell('key '+e.key+' in '+(document.activeElement.ariaLabel||document.activeElement.tagName)),true);
addEventListener('input',e=>tell(e.target.ariaLabel+' holds '+e.target.value),true);tell('up');"#;

static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn told() -> Vec<String> {
    TOLD.lock().unwrap().clone()
}

fn answer(mut to: TcpStream, port: u16) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    if let Some(what) = asked.split("/told?").nth(1).and_then(|a| a.split('&').next()) {
        TOLD.lock().unwrap().push(what.replace("%20", " "));
    }
    let page = if asked.contains("/frame") { FRAME } else { PAGE };
    let page = page.replace("TELL", TELL).replace("PORT", &port.to_string());
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{page}", page.len());
}

/// Under both names of this machine, since the frame has to be another website's.
fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    let six = TcpListener::bind(("::1", port)).ok();
    for at in [Some(at), six].into_iter().flatten() {
        std::thread::spawn(move || {
            at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to, port))));
        });
    }
    port
}

struct Nobody;

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::No
    }
}

fn call() -> Call<'static> {
    Call { caller: who::agent(1), person: &Nobody, cancelled: &|| false }
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// The person's key, as from the hardware, or to this process as the hands send one.
fn key(to: Option<u32>, code: u16, flags: CGEventFlags) {
    let source = CGEventSource::new(if to.is_some() {
        CGEventSourceStateID::Private
    } else {
        CGEventSourceStateID::HIDSystemState
    });
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), flags);
        match to {
            Some(pid) => CGEvent::post_to_pid(pid as i32, event.as_deref()),
            None => CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref()),
        }
        if to.is_none() {
            pause(15);
        }
    }
}

fn click(at: CGPoint) {
    for sort in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(None, sort, at, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(30);
    }
}

/// macOS lets a request pass now and then, so it is made again.
fn bring(pid: u32) {
    let mut asked = 0;
    form::wait("it to be in front", || {
        if asked % 20 == 0 {
            assert!(mac_hands::quirks::bring_without_windows(pid.into()));
        }
        asked += 1;
        (form::front() == Some(pid)).then_some(())
    });
}

fn signal(which: &str, pid: u32) {
    let _ = Command::new("kill").args([which, &pid.to_string()]).status();
}

struct Browser {
    name: &'static str,
    port: u16,
    pid: u32,
    theirs: u32,
    engine: Engine,
    /// What had the cursor when they were in the address bar.
    bar: CFRetained<AXUIElement>,
}

/// What they typed and what the clipboard has are of this test, so they may be shown.
fn text(el: &AXUIElement) -> String {
    let value = placed::ask(el, "AXValue");
    value.and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string())).unwrap_or("not told".into())
}

fn has_cursor(pid: u32) -> Option<CFRetained<AXUIElement>> {
    // SAFETY: a number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    placed::ask(&app, "AXFocusedUIElement")?.downcast::<AXUIElement>().ok()
}

fn sort(pid: u32) -> String {
    let words = |el: &AXUIElement, name| {
        placed::ask(el, name)
            .and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string()))
            .unwrap_or_default()
    };
    has_cursor(pid).map_or("nothing".into(), |el| {
        ["AXRole", "AXDescription", "AXTitle"].map(|n| words(&el, n)).join("/")
    })
}

/// Opens the page. Started without a word Chrome puts a tab of its own over it, "What's New" (macOS 26, run 52287774243).
fn shows(name: &str, page: &str) {
    let mut open = Command::new("open");
    open.args(["-a", name]);
    if name != "Safari" {
        let home = std::env::temp_dir().join("thirdhand-bar");
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", home.display()));
    }
    assert!(open.arg(page).status().unwrap().success());
}

/// A new page, in which the person used one field. Then they go to the address bar, type two letters, and to their own app.
fn left(name: &str, port: u16, theirs: u32) -> (u32, CFRetained<AXUIElement>) {
    TOLD.lock().unwrap().clear();
    let at = format!("http://127.0.0.1:{port}/page");
    shows(name, &at);
    let both = || ["page up", "frame up"].iter().all(|up| told().iter().any(|t| t == up)).then_some(());
    let end = clock::now() + Duration::from_secs(45);
    while both().is_none() {
        assert!(clock::now() < end, "{name}: the page and its frame didn't come: {:?}", told());
        pause(50);
    }
    let pid = form::wait("the browser in front", || form::front().filter(|f| *f != theirs));
    pause(1500);
    click(placed::placed(pid, "Bar", 40.0));
    pause(500);
    key(None, 46, CGEventFlags::empty());
    form::wait("the person's letter in their field", || {
        told().iter().any(|t| t == "page Mine holds m").then_some(())
    });
    key(None, 37, CGEventFlags::MaskCommand);
    pause(500);
    (0..2).for_each(|_| key(None, 12, CGEventFlags::empty()));
    pause(700);
    let bar = has_cursor(pid).expect("nothing has the cursor in the address bar");
    println!("BAR {name}: they typed in the address bar, which is {} and holds {:?}", sort(pid), text(&bar));
    bring(theirs);
    // Longer than what still counts as theirs while a step begins.
    pause(2500);
    (pid, bar)
}

impl Browser {
    /// Does it, and says what came of it on every side.
    fn lands(&self, what: &str, theirs: &form::Form, does: impl FnOnce() -> String) {
        let (named, had, their) = (sort(self.pid), told().len(), theirs.told_by(1).len());
        let was = text(&self.bar);
        let said = does();
        pause(700);
        println!(
            "BAR {}, {what}: cursor in {named}, then {}. The pages {:?}. The bar {was:?}, then {:?}. Their app {:?}. {said}",
            self.name,
            sort(self.pid),
            told().split_off(had),
            text(&self.bar),
            theirs.told_by(1).split_off(their),
        );
    }

    fn act(&self, step: Value) -> String {
        let out = self.engine.act(&call(), self.name, &json!([step]));
        let said = if out.receipts.is_empty() { out.text } else { String::new() };
        format!("Lent {} times, {:?} {said}", out.borrowed.len(), out.receipts)
    }

    /// A browser tells its pages only a while after it was first asked for them.
    fn number_of(&self, field: &str) -> String {
        let end = clock::now() + Duration::from_secs(20);
        loop {
            let look = self.engine.look(&call(), Some(self.name), None, None).text;
            let line = look.lines().find(|l| l.contains(&format!("\"{field}\"")));
            if let Some(n) = line.and_then(|l| Some(l.split_once('[')?.1.split_once(']')?.0.to_owned())) {
                return n;
            }
            assert!(clock::now() < end, "{}: no field {field} in {look}", self.name);
            pause(300);
        }
    }

    /// The agent clicks this field, and then each key goes the way that `how` says.
    fn field(&self, field: &str, theirs: &form::Form) {
        let number = self.number_of(field);
        self.lands(&format!("{field}: the click"), theirs, || {
            self.act(json!({"do": "click", "target": number}))
        });
        self.lands(&format!("{field}: a letter alone, from behind"), theirs, || {
            key(Some(self.pid), 0, CGEventFlags::empty());
            String::new()
        });
        // What comes forward sooner after a step of ours counts as our doing, and the hands send it back.
        pause(4000);
        self.lands(&format!("{field}: a letter alone, in front"), theirs, || {
            bring(self.pid);
            key(Some(self.pid), 0, CGEventFlags::empty());
            pause(300);
            bring(self.theirs);
            String::new()
        });
        pause(2500);
        for press in ["z", "cmd+v", "escape", "return"] {
            self.lands(&format!("{field}: a step presses {press}"), theirs, || {
                self.act(json!({"do": "press", "target": press}))
            });
        }
    }

    /// Whether a key for the browser can reach the person's app: it is brought forward, gets a key, and theirs is back at once.
    fn astray(&self, theirs: &form::Form, hangs: bool) {
        for (what, code, flags) in
            [("a letter", 0, CGEventFlags::empty()), ("cmd+v", 9, CGEventFlags::MaskCommand)]
        {
            let (their, had) = (theirs.told_by(1).len(), told().len());
            for n in 0..20 {
                bring(self.pid);
                if hangs {
                    signal("-STOP", self.pid);
                }
                key(Some(self.pid), code, flags);
                // From at once to 57 ms later.
                pause(n * 3);
                assert!(mac_hands::quirks::bring_without_windows(self.theirs.into()));
                pause(if hangs { 400 } else { 0 });
                if hangs {
                    signal("-CONT", self.pid);
                }
                form::wait("theirs back", || (form::front() == Some(self.theirs)).then_some(()));
                pause(250);
            }
            pause(1000);
            let arrived = told().split_off(had).iter().filter(|t| t.contains(" key ")).count();
            println!(
                "BAR {}, {what} 20 times and theirs back at once, the browser {}: their app was told {:?}, the pages {}, the bar {:?}",
                self.name,
                if hangs { "hangs for 0.4 s" } else { "is idle" },
                theirs.told_by(1).split_off(their),
                arrived,
                text(&self.bar),
            );
            assert!(code != 0 || arrived > 0, "no letter arrived anywhere, so this shows nothing");
        }
    }

    /// The same by steps, while the browser hangs again and again.
    fn by_steps(&self, theirs: &form::Form) {
        let (over, pid) = (Arc::new(AtomicBool::new(false)), self.pid);
        let their = theirs.told_by(1).len();
        let stutters = std::thread::spawn({
            let over = Arc::clone(&over);
            move || {
                while !over.load(SeqCst) {
                    signal("-STOP", pid);
                    pause(150);
                    signal("-CONT", pid);
                    pause(70);
                }
            }
        });
        let mut lent = 0;
        for n in 0..12 {
            // The last one only ever goes with the front lent.
            let press = ["z", "cmd+v", "cmd+s"][n % 3];
            let said = self.act(json!({"do": "press", "target": press}));
            lent += usize::from(!said.starts_with("Lent 0"));
            println!("       {press} while it stutters: {said}");
        }
        over.store(true, SeqCst);
        stutters.join().unwrap();
        pause(1000);
        println!(
            "BAR {}, 12 steps while the browser stutters, the front lent in {lent}: their app was told {:?}, the bar {:?}",
            self.name,
            theirs.told_by(1).split_off(their),
            text(&self.bar),
        );
        assert!(lent > 0, "the front was never lent, so this shows nothing");
    }
}

fn one(name: &'static str, port: u16, theirs: &form::Form) -> usize {
    let mut failed = 0;
    let parts: &[&str] = if name == "Safari" { &["goes back"] } else { &["half typed", "keys astray"] };
    for &field in parts {
        let _ = Command::new("pkill").args(["-CONT", "-x", name]).status();
        let _ = Command::new("pkill").args(["-x", name]).status();
        pause(2500);
        let tried = std::panic::AssertUnwindSafe(|| part(name, field, port, theirs));
        failed += usize::from(std::panic::catch_unwind(tried).is_err());
    }
    failed
}

fn part(name: &'static str, field: &str, port: u16, theirs: &form::Form) {
    let (pid, bar) = left(name, port, theirs.theirs);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let it = Browser { name, port, pid, theirs: theirs.theirs, engine, bar };
    // Its pages are told only once someone asks for them.
    it.engine.look(&call(), Some(name), None, None);
    if field == "half typed" {
        it.half_typed(theirs);
    } else if field == "goes back" {
        it.they_type_on(theirs, false);
        it.they_type_on(theirs, true);
    } else if field == "keys astray" {
        println!("       {}", it.act(json!({"do": "click", "target": it.number_of("Mine")})));
        pause(4000);
        it.astray(theirs, false);
        it.astray(theirs, true);
        it.by_steps(theirs);
    } else {
        it.field(field, theirs);
    }
    println!("BAR {name}: port {}", it.port);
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
    assert!(hosted, "this opens windows: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-bar-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        form::build(&folder);
        let theirs = form::open(&folder, 0);
        assert!(Command::new("sh").args(["-c", "printf PASTED | pbcopy"]).status().unwrap().success());
        // That their app writes keys down at all.
        key(None, 0, CGEventFlags::empty());
        pause(500);
        let mut failed = usize::from(!theirs.told_by(1).iter().any(|t| t == "KEY 0"));
        let port = serve();
        for name in ["Google Chrome", "Safari"] {
            failed += one(name, port, &theirs);
            let _ = Command::new("pkill").args(["-CONT", "-x", name]).status();
            let _ = Command::new("pkill").args(["-x", name]).status();
        }
        drop(theirs);
        println!("{} the address bar was measured", if failed == 0 { "ok    " } else { "FAILED" });
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}
