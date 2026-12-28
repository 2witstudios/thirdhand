//! The person left the cursor in a field of the browser's own, the address bar or the one that finds in the page, with half a text of
//! theirs in it. No key of ours may go there, unless we put the cursor there ourselves. By what the bar, the page and their app hold
//! afterwards, in Chrome and in Safari. It opens windows and takes the front: `cargo test -p mac-hands --test bar -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// Other tests use more of these.
#[allow(dead_code)]
mod form;
#[allow(dead_code)]
mod placed;
mod who;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper, quirks};
use objc2::MainThreadMarker;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFRetained, CFString, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};
use serde_json::{Value, json};

const PAGE: &str = r#"<!doctype html><title>Page</title><input aria-label=City><button onclick="tell('did Buy')">Buy</button>
<button onclick="tell('said '+prompt('Which one?'))">Asks</button>
<textarea aria-label=Mine style="position:fixed;left:0;top:100px;width:95%;height:250px"></textarea>
<script>let n=0;function tell(s){new Image().src='/told?'+encodeURIComponent(s)+'&'+(++n)}
addEventListener('keydown',e=>tell('key '+e.key+' in '+(document.activeElement.ariaLabel||document.activeElement.tagName)),true);
addEventListener('input',e=>tell(e.target.ariaLabel+' holds '+e.target.value),true);tell('up');</script>"#;

/// Letters, by where they are on the keyboard.
const F: u16 = 3;
const L: u16 = 37;
const M: u16 = 46;
const Q: u16 = 12;
const W: u16 = 13;

static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn told() -> Vec<String> {
    TOLD.lock().unwrap().clone()
}

fn answer(mut to: TcpStream) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    if let Some(what) = asked.split("/told?").nth(1).and_then(|a| a.split('&').next()) {
        TOLD.lock().unwrap().push(what.replace("%20", " "));
    }
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{PAGE}", PAGE.len());
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to))));
    });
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

/// The person's key, as from the hardware.
fn key(code: u16, flags: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(15);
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
            assert!(quirks::bring_without_windows(pid.into()));
        }
        asked += 1;
        (form::front() == Some(pid)).then_some(())
    });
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

struct Browser<'a> {
    name: &'static str,
    pid: u32,
    /// The middle of its page.
    page: CGPoint,
    theirs: &'a form::Form,
    engine: Engine,
    wrong: usize,
}

impl Browser<'_> {
    fn check(&mut self, what: &str, ok: bool) {
        println!("{} {}: {what}", if ok { "ok    " } else { "WRONG " }, self.name);
        self.wrong += usize::from(!ok);
    }

    /// A new agent, and one line about what each step of it did.
    fn anew(&mut self) {
        self.engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        self.engine.look(&call(), Some(self.name), None, None);
    }

    /// The receipt, and how often the front was lent for it.
    fn act(&self, step: Value) -> (String, usize) {
        let out = self.engine.act(&call(), self.name, &json!([step]));
        println!("       {step}: lent {} times, {:?}", out.borrowed.len(), out.receipts);
        pause(700);
        (format!("{:?}", out.receipts), out.borrowed.len())
    }

    /// They write a letter in the page, go to this field of the browser's own by its key, write "qq" there, and go to their own app.
    fn half(&self, field: u16) -> CFRetained<AXUIElement> {
        bring(self.pid);
        click(self.page);
        pause(300);
        let had = told().len();
        key(M, CGEventFlags::empty());
        form::wait("the person's letter in their field", || {
            told()[had..].iter().any(|t| t.starts_with("Mine holds")).then_some(())
        });
        key(field, CGEventFlags::MaskCommand);
        pause(500);
        (0..2).for_each(|_| key(Q, CGEventFlags::empty()));
        let bar = form::wait("their two letters in the browser's field", || {
            has_cursor(self.pid).filter(|el| text(el).starts_with("qq"))
        });
        self.goes();
        bar
    }

    fn goes(&self) {
        bring(self.theirs.theirs);
        // Longer than what still counts as theirs while a step begins.
        pause(2500);
    }

    /// Nothing of ours is in their half text, in the field that they wrote in, or in their app, and no page was opened.
    fn untouched(&self, bar: &AXUIElement, had: usize, apps: usize) -> bool {
        let told = told().split_off(had);
        let page = told.iter().any(|t| t == "up" || t.contains("Mine"));
        let holds = text(bar);
        let app = self.theirs.told_by(1).split_off(apps);
        println!("       their field holds {holds:?}, the page was told {told:?}, their app {app:?}");
        holds.starts_with("qq")
            && !holds.contains('z')
            && !holds.contains("PASTED")
            && !page
            && app.is_empty()
    }

    fn refused(&mut self, field: u16, called: &str) {
        for before in ["Buy", "City"] {
            for press in ["z", "return", "escape", "cmd+v"] {
                let bar = self.half(field);
                self.anew();
                // Something of the page is used first, so that only the cursor speaks against the key.
                if before == "Buy" {
                    self.act(json!({"do": "click", "target": "Buy"}));
                } else {
                    self.act(json!({"do": "type", "target": "City", "text": "Oslo"}));
                }
                let (had, apps) = (told().len(), self.theirs.told_by(1).len());
                let (said, lent) = self.act(json!({"do": "press", "target": press}));
                let whole = self.untouched(&bar, had, apps);
                self.check(
                    &format!("{press} leaves what they typed in {called} alone, after {before}"),
                    whole,
                );
                // After typing the cursor can be in our own field, and there the key may go.
                if before == "Buy" {
                    // Pasting is judged only in front if no field is named from behind: the engine wants to see where it goes.
                    let paste = press == "cmd+v" && lent < 2 && said.contains("stayed disabled");
                    let no = said.contains("Refused") || said.contains("Nothing was pressed");
                    self.check(
                        &format!("{press} is refused, and the front isn't lent for it: {said}"),
                        no && lent == 0 || paste,
                    );
                }
            }
        }
    }

    /// The cursor is in a field of the browser's own by our doing, so there our keys go.
    fn ours(&mut self) {
        let holds = |it: &Self| has_cursor(it.pid).map_or("nothing named".into(), |el| text(&el));
        for opens in ["cmd+l", "cmd+n"] {
            self.fresh();
            self.act(json!({"do": "press", "target": opens}));
            self.act(json!({"do": "press", "target": "z"}));
            bring(self.pid);
            pause(500);
            let now = holds(self);
            if opens == "cmd+n" {
                // Else it stays the window in use, and what comes next is about the page's.
                key(W, CGEventFlags::MaskCommand);
                pause(1000);
            }
            self.check(
                &format!("after our {opens} our letter is in the address bar: {now:?}"),
                now.starts_with('z'),
            );
        }

        self.fresh();
        let had = told().len();
        self.act(json!({"do": "click", "target": "Asks"}));
        // Only its number tells the question's field, and a letter goes nowhere before it is known what the cursor is in.
        let look = self.engine.look(&call(), Some(self.name), None, None).text;
        println!("{look}");
        let asked = look.lines().skip_while(|l| !l.trim_start().starts_with("dialog"));
        let field = asked.filter(|l| l.contains("] textfield")).find_map(|l| l.split(['[', ']']).nth(1));
        self.act(json!({"do": "type", "target": field.unwrap_or("no field"), "text": "z"}));
        self.act(json!({"do": "press", "target": "return"}));
        let said = told().split_off(had);
        self.check(
            &format!("the page's question gets our answer: {said:?}"),
            said.iter().any(|t| t == "said z"),
        );

        // They write in the address bar after we brought the cursor there.
        self.fresh();
        self.act(json!({"do": "press", "target": "cmd+l"}));
        bring(self.pid);
        pause(500);
        (0..2).for_each(|_| key(Q, CGEventFlags::empty()));
        let bar = form::wait("their two letters in the address bar", || {
            has_cursor(self.pid).filter(|el| text(el).starts_with("qq"))
        });
        self.goes();
        let (had, apps) = (told().len(), self.theirs.told_by(1).len());
        let (said, lent) = self.act(json!({"do": "press", "target": "z"}));
        let whole = self.untouched(&bar, had, apps);
        let no = said.contains("Refused") || said.contains("The person was in that window last");
        self.check("once they wrote there too, no key goes", whole && no && lent == 0);
    }

    /// We use a button of the page, with nothing of theirs half typed.
    fn fresh(&mut self) {
        bring(self.pid);
        click(self.page);
        self.goes();
        self.anew();
        self.act(json!({"do": "click", "target": "Buy"}));
    }

    /// Finding in the page brings the cursor away from their half text, which has to stay.
    fn finds(&mut self) {
        let bar = self.half(L);
        self.anew();
        self.act(json!({"do": "click", "target": "Buy"}));
        self.act(json!({"do": "press", "target": "cmd+f"}));
        self.act(json!({"do": "press", "target": "z"}));
        let kept = text(&bar);
        bring(self.pid);
        pause(500);
        let found = has_cursor(self.pid).map_or("nothing named".into(), |el| text(&el));
        self.check(&format!("what we look for is in the field for it: {found:?}"), found.starts_with('z'));
        self.check(&format!("and their half address is still there: {kept:?}"), kept.starts_with("qq"));
    }
}

fn ends(name: &str) {
    let _ = Command::new("pkill").args(["-x", name]).status();
    form::wait("the browser to have ended", || {
        (!Command::new("pgrep").args(["-x", name]).output().unwrap().status.success()).then_some(())
    });
    pause(1500);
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

/// Gives how many of these went wrong. One that can't be done is one of them, and doesn't keep the others from being tried.
fn part(name: &'static str, part: &str, port: u16, theirs: &form::Form) -> usize {
    ends(name);
    let had = told().len();
    let at = format!("http://127.0.0.1:{port}/page");
    shows(name, &at);
    let end = clock::now() + Duration::from_secs(45);
    while !told()[had..].iter().any(|t| t == "up") {
        assert!(clock::now() < end, "{name}: the page didn't come: {:?}", told());
        pause(50);
    }
    let pid = form::wait("the browser in front", || form::front().filter(|f| *f != theirs.theirs));
    pause(1500);
    let page = placed::placed(pid, "Page", 40.0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let mut it = Browser { name, pid, page, theirs, engine, wrong: 0 };
    match part {
        "the address bar" => it.refused(L, part),
        "the field that finds" => it.refused(F, part),
        "ours" => it.ours(),
        _ => it.finds(),
    }
    it.wrong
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
        let port = serve();
        let mut failed = 0;
        for name in ["Google Chrome", "Safari"] {
            for what in ["the address bar", "the field that finds", "ours", "finding"] {
                let tried = std::panic::AssertUnwindSafe(|| part(name, what, port, &theirs));
                let wrong = std::panic::catch_unwind(tried).unwrap_or(1);
                println!(
                    "{} {name}, {what}: {wrong} went wrong",
                    if wrong == 0 { "ok    " } else { "FAILED" }
                );
                failed += wrong;
            }
            ends(name);
        }
        drop(theirs);
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}
