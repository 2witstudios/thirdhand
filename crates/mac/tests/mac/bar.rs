//! For a trial only. The person left the cursor in a field of the browser's own, the address bar or the one that finds in the page, with half a text of
//! theirs in it. No key of ours may go there, unless we put the cursor there ourselves. By what the bar, the page and their app hold
//! afterwards, in Chrome and in Safari. It opens windows and takes the front: `cargo test -p mac-hands --test bar -- --ignored`.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// Other tests use more of these.
#[allow(dead_code)]
mod form;
#[allow(dead_code)]
mod placed;
mod who;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper, quirks};
use objc2::MainThreadMarker;
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRange, CFRetained, CFString, CFType, CGPoint, CGSize};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};

const PAGE: &str = r#"<!doctype html><title>Page</title><input aria-label=City><button onclick="tell('did Buy')">Buy</button>
<button onclick="tell('did Busy');setTimeout(()=>{let e=Date.now()+400;while(Date.now()<e);},30)">Busy</button>
<div contenteditable role=textbox aria-label=Rich style="position:fixed;left:0;top:60px;width:95%;height:70px;border:1px solid"></div>
<textarea aria-label=Mine style="position:fixed;left:0;top:150px;width:95%;height:150px"></textarea>
<script>let n=0;function tell(s){new Image().src='/told?'+encodeURIComponent(s)+'&'+(++n)}
for(const what of ['focus','blur','change','keydown','input'])addEventListener(what,e=>{if(!e.target.ariaLabel&&what!='keydown')return;
tell(what+' '+(what=='keydown'?e.key+' in '+document.activeElement.ariaLabel:e.target.ariaLabel)+(what=='input'?' = '+(e.target.value??e.target.innerText):''))},true);tell('up');</script>"#;

/// Letters, by where they are on the keyboard.
const F: u16 = 3;
const L: u16 = 37;
const Q: u16 = 12;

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

/// Where they leave the cursor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    BarEnd,
    BarMiddle,
    BarChosen,
    Find,
    MineMiddle,
    MineChosen,
    RichMiddle,
}

const PLACES: [Place; 7] = [
    Place::BarEnd,
    Place::BarMiddle,
    Place::BarChosen,
    Place::Find,
    Place::MineMiddle,
    Place::MineChosen,
    Place::RichMiddle,
];

/// What is done in the page from behind.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Nothing,
    ValueAlone,
    CursorThenValue,
    ChosenTextAlone,
    Buy,
    RichAlone,
    RichWithCursor,
}

const LEFT: u16 = 123;
const DELETE: u16 = 51;
const ESCAPE: u16 = 53;
const A: u16 = 0;
const K: u16 = 40;

type Held = CFRetained<AXUIElement>;

struct Tab {
    name: &'static str,
    pid: u32,
    theirs: u32,
}

fn words(el: &AXUIElement, name: &'static str) -> String {
    placed::ask(el, name).and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string())).unwrap_or_default()
}

fn flag(el: &AXUIElement, name: &'static str) -> Option<bool> {
    placed::ask(el, name)?.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
}

fn inside(el: &AXUIElement) -> Vec<Held> {
    let Some(all) = placed::ask(el, "AXChildren").and_then(|a| a.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    // SAFETY: Accessibility gives arrays of CF objects only, and each is looked at.
    let all: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().filter_map(|e| e.downcast::<AXUIElement>().ok()).collect()
}

/// All of these outside the page, or in it.
fn find(el: &AXUIElement, page: bool, within: bool, deep: usize, out: &mut Vec<Held>) {
    if deep > 40 || out.len() > 400 {
        return;
    }
    for c in inside(el) {
        let role = words(&c, "AXRole");
        let web = within || role == "AXWebArea";
        if web && !page {
            continue;
        }
        find(&c, page, web, deep + 1, out);
        if within == page {
            out.push(c);
        }
    }
}

fn set(el: &AXUIElement, name: &'static str, to: &CFType) -> i32 {
    // SAFETY: the value is of the sort this name takes, or the app says no.
    unsafe { el.set_attribute_value(&CFString::from_static_str(name), to) }.0
}

fn range(el: &AXUIElement) -> Option<(isize, isize)> {
    let value = placed::ask(el, "AXSelectedTextRange")?.downcast::<AXValue>().ok()?;
    let mut range = CFRange { location: 0, length: 0 };
    // SAFETY: it says no if it is of another sort, and the place is ours.
    unsafe { value.value(AXValueType::CFRange, NonNull::from(&mut range).cast()) }
        .then_some((range.location, range.length))
}

/// What is known of the cursor from behind, before anything is done.
struct Left {
    named: String,
    el: Option<Held>,
    range: Option<CFRetained<CFType>>,
    marks: Option<CFRetained<CFType>>,
    text: String,
    says: String,
}

impl Tab {
    fn app(&self) -> Held {
        // SAFETY: a number.
        unsafe { AXUIElement::new_application(self.pid as i32) }
    }

    fn window(&self) -> Held {
        form::wait("the browser's window", || {
            let front = placed::ask(&self.app(), "AXFocusedWindow")
                .or_else(|| placed::ask(&self.app(), "AXMainWindow"));
            front?.downcast::<AXUIElement>().ok()
        })
    }

    fn part(&self, label: &str) -> Held {
        let began = clock::now();
        let mut told = false;
        form::wait(label, || {
            let mut all = Vec::new();
            find(&self.window(), true, false, 0, &mut all);
            if !told && clock::now().since(began) > Duration::from_secs(8) {
                told = true;
                println!(
                    "       no {label} in {:?}, {} in its page:",
                    words(&self.window(), "AXTitle"),
                    all.len()
                );
                for el in all.iter().take(30) {
                    println!("       {:?}", ["AXRole", "AXDescription", "AXTitle"].map(|n| words(el, n)));
                }
            }
            all.into_iter().find(|el| words(el, "AXDescription") == label || words(el, "AXTitle") == label)
        })
    }

    fn middle(&self, label: &str) -> CGPoint {
        let el = self.part(label);
        let (mut at, mut size) = (CGPoint::ZERO, CGSize::ZERO);
        for (name, sort, to) in [
            ("AXPosition", AXValueType::CGPoint, NonNull::from(&mut at).cast()),
            ("AXSize", AXValueType::CGSize, NonNull::from(&mut size).cast()),
        ] {
            let value = placed::ask(&el, name).and_then(|v| v.downcast::<AXValue>().ok()).expect("a place");
            // SAFETY: it says no if it is of another sort, and the place is ours.
            assert!(unsafe { value.value(sort, to) });
        }
        CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    }

    /// They empty this field of the page, so that each round begins alike.
    fn empty(&self, label: &str) {
        click(self.middle(label));
        pause(150);
        key(A, CGEventFlags::MaskCommand);
        key(DELETE, CGEventFlags::empty());
        pause(100);
    }

    /// They leave it there, and go to their own app. Gives what had the cursor.
    fn leaves(&self, place: Place) -> Held {
        bring(self.pid);
        pause(200);
        for _ in 0..2 {
            key(ESCAPE, CGEventFlags::empty());
        }
        for label in ["City", "Rich", "Mine"] {
            self.empty(label);
        }
        match place {
            Place::BarEnd | Place::BarMiddle | Place::BarChosen => key(L, CGEventFlags::MaskCommand),
            Place::Find => key(F, CGEventFlags::MaskCommand),
            Place::MineMiddle | Place::MineChosen => click(self.middle("Mine")),
            Place::RichMiddle => click(self.middle("Rich")),
        }
        pause(500);
        for _ in 0..3 {
            key(Q, CGEventFlags::empty());
        }
        pause(300);
        match place {
            Place::BarMiddle | Place::MineMiddle | Place::RichMiddle => key(LEFT, CGEventFlags::empty()),
            Place::BarChosen | Place::MineChosen => key(LEFT, CGEventFlags::MaskShift),
            Place::BarEnd | Place::Find => {}
        }
        pause(400);
        let has = form::wait("what has the cursor in front", || has_cursor(self.pid));
        bring(self.theirs);
        pause(900);
        has
    }

    /// What can be told from behind. If nothing is named, the browser's own fields are asked.
    fn left(&self, truly: &Held) -> Left {
        let began = clock::now();
        let sort = |el: &AXUIElement| ["AXRole", "AXDescription", "AXTitle"].map(|n| words(el, n)).join("/");
        let named = has_cursor(self.pid);
        let says = named.as_ref().map_or("nothing".into(), |el| sort(el));
        let is_field = named.as_ref().is_some_and(|el| {
            ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"].contains(&&*words(el, "AXRole"))
        });
        let (mut own, mut el) = (Vec::new(), named.filter(|_| is_field));
        if el.is_none() {
            let mut all = Vec::new();
            find(&self.window(), false, false, 0, &mut all);
            for f in all {
                if !["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"]
                    .contains(&&*words(&f, "AXRole"))
                {
                    continue;
                }
                own.push(format!(
                    "{} has the cursor {:?}, {:?} at {:?}{}",
                    sort(&f),
                    flag(&f, "AXFocused"),
                    text(&f),
                    range(&f),
                    if f == *truly { " THE ONE" } else { "" }
                ));
                if flag(&f, "AXFocused") == Some(true) {
                    el = Some(f);
                }
            }
        }
        let el = el.or_else(|| {
            own.push("NOT TOLD FROM BEHIND, taken from before".into());
            Some(truly.clone())
        });
        let of = |name| el.as_ref().and_then(|el| placed::ask(el, name));
        Left {
            named: says,
            range: of("AXSelectedTextRange"),
            marks: of("AXSelectedTextMarkerRange"),
            text: el.as_ref().map_or(String::new(), |el| text(el)),
            says: format!(
                "right {}, at {:?}, {own:?}, asked for {:?}",
                el.as_ref() == Some(truly),
                el.as_ref().and_then(|e| range(e)),
                clock::now().since(began)
            ),
            el,
        }
    }

    /// Puts it back as it was, and says what the app answered.
    fn back(&self, left: &Left) -> String {
        let began = clock::now();
        let Some(el) = &left.el else { return "nothing to put back".into() };
        let cursor = set(el, "AXFocused", CFBoolean::new(true));
        let after = range(el);
        let at = left.range.as_ref().map(|r| set(el, "AXSelectedTextRange", r));
        let marks = if range(el).is_none() || words(el, "AXRole") == "AXTextArea" {
            left.marks.as_ref().map(|r| set(el, "AXSelectedTextMarkerRange", r))
        } else {
            None
        };
        format!(
            "cursor {cursor}, then at {after:?}, place {at:?}, marks {marks:?}, now at {:?}, took {:?}",
            range(el),
            clock::now().since(began)
        )
    }

    fn does(&self, does: Does) -> String {
        let value = |label: &str, cursor: bool, name: &'static str| {
            let el = self.part(label);
            let cursor = cursor.then(|| set(&el, "AXFocused", CFBoolean::new(true)));
            let done = set(&el, name, &CFString::from_static_str("Oslo"));
            pause(150);
            format!(
                "cursor {cursor:?}, {name} {done}, it holds {:?}, ChromeAXNodeId {}",
                text(&el),
                placed::ask(&el, "ChromeAXNodeId").is_some()
            )
        };
        match does {
            Does::Nothing => String::new(),
            Does::ValueAlone => value("City", false, "AXValue"),
            Does::CursorThenValue => value("City", true, "AXValue"),
            Does::ChosenTextAlone => value("City", false, "AXSelectedText"),
            Does::RichAlone => value("Rich", false, "AXValue"),
            Does::RichWithCursor => value("Rich", true, "AXValue"),
            Does::Buy => {
                let el = self.part("Buy");
                // SAFETY: any name may be given.
                let done = unsafe { el.perform_action(&CFString::from_static_str("AXPress")) }.0;
                pause(150);
                format!("AXPress {done}")
            }
        }
    }

    /// Who tells what has the cursor once they are away: the app, its window, the page, or the field itself. Before our engine has asked for the page
    /// and after, and in the first moments behind.
    fn names(&self, place: Place, engine: &Engine) {
        let el =
            |of: &AXUIElement, name| placed::ask(of, name).and_then(|v| v.downcast::<AXUIElement>().ok());
        let truly = self.leaves(place);
        let page = || {
            let mut at = truly.clone();
            while words(&at, "AXRole") != "AXWebArea" {
                at = el(&at, "AXParent")?;
            }
            Some(at)
        };
        let app = self.app();
        let is = |what: Option<Held>| match what {
            None => "nothing".to_owned(),
            Some(el) if el == truly => "RIGHT".to_owned(),
            Some(el) => format!("{:?}", ["AXRole", "AXDescription"].map(|n| words(&el, n))),
        };
        let say = |when: &str| {
            println!(
                "NAMES {} {place:?} {when}: the app {}, its window {}, the page {}, the page has it {:?}, the field has it {:?}, its place {:?}, its text {:?}, the page's chosen {}, the window in use {}",
                self.name,
                is(el(&app, "AXFocusedUIElement")),
                is(el(&self.window(), "AXFocusedUIElement")),
                is(page().and_then(|p| el(&p, "AXFocusedUIElement"))),
                page().and_then(|p| flag(&p, "AXFocused")),
                flag(&truly, "AXFocused"),
                range(&truly),
                text(&truly),
                page().is_some_and(|p| placed::ask(&p, "AXSelectedTextMarkerRange").is_some()),
                el(&app, "AXFocusedWindow").is_some(),
            );
        };
        say("behind");
        engine.look(&call(), Some(self.name), None, None);
        say("behind, after a look");
        bring(self.pid);
        pause(500);
        say("in front");
        // As they go: is it named until it is behind, and for how long after?
        assert!(quirks::bring_without_windows(self.theirs.into()));
        let (from, mut last) = (clock::now(), String::new());
        while clock::now().since(from) < Duration::from_millis(1500) {
            let now = format!(
                "{}, theirs in front {}",
                is(el(&app, "AXFocusedUIElement")),
                form::front() == Some(self.theirs)
            );
            if now != last {
                println!(
                    "NAMES {} {place:?} leaving, after {:?}: the app {now}",
                    self.name,
                    clock::now().since(from)
                );
                last = now;
            }
            pause(5);
        }
    }

    /// Can the cursor be moved by choosing a place in the text, so that the browser doesn't come forward for it as it does when a field is given the
    /// cursor? Into City, a text written there, and back.
    fn marks(&self, place: Place, chooses: bool) {
        let truly = self.leaves(place);
        let mut page = self.part("City");
        while words(&page, "AXRole") != "AXWebArea" {
            page = placed::ask(&page, "AXParent").unwrap().downcast::<AXUIElement>().ok().unwrap();
        }
        let city = self.part("City");
        let was = placed::ask(&truly, "AXSelectedTextMarkerRange");
        let (at, had) = (range(&truly), told().len());
        let mut value: *const CFType = std::ptr::null();
        // SAFETY: the place is ours, and what it is given belongs to us.
        let asked = unsafe {
            city.copy_parameterized_attribute_value(
                &CFString::from_static_str("AXTextMarkerRangeForUIElement"),
                &city,
                NonNull::from(&mut value),
            )
        };
        // SAFETY: as above.
        let of_city = NonNull::new(value.cast_mut()).map(|v| unsafe { CFRetained::from_raw(v) });
        let who = || has_cursor(self.pid).map_or("nothing".into(), |el| words(&el, "AXDescription"));
        let front = || form::front() == Some(self.theirs);
        let into = if chooses {
            of_city.as_ref().map(|r| set(&page, "AXSelectedTextMarkerRange", r))
        } else {
            Some(set(&city, "AXFocused", CFBoolean::new(true)))
        };
        pause(250);
        let after_in = (who(), front());
        let wrote = set(&city, "AXValue", &CFString::from_static_str("Oslo"));
        pause(250);
        let after_text = (text(&city), text(&truly), front());
        let back = if chooses {
            was.as_ref().map(|r| set(&page, "AXSelectedTextMarkerRange", r))
        } else {
            Some(set(&truly, "AXFocused", CFBoolean::new(true)))
        };
        pause(250);
        let after_back = (who(), range(&truly), front());
        let heard = told().split_off(had);
        bring(self.pid);
        pause(300);
        key(K, CGEventFlags::empty());
        pause(500);
        println!(
            "MARKS {} {place:?} by choosing {chooses}: at {at:?}, range of City {} {}, theirs {}; into {into:?} then {after_in:?}; wrote {wrote} then {after_text:?}; back {back:?} then {after_back:?}; heard {heard:?}; after their k {}",
            self.name,
            asked.0,
            of_city.is_some(),
            was.is_some(),
            self.texts(&truly)
        );
    }

    fn texts(&self, truly: &Held) -> String {
        let page = ["City", "Rich", "Mine"].map(|l| format!("{l} {:?}", text(&self.part(l)))).join(", ");
        format!("their field {:?}, {page}", text(truly))
    }

    fn round(&self, place: Place, does: Does, puts: bool) {
        let truly = self.leaves(place);
        let left = self.left(&truly);
        let had = told().len();
        let done = self.does(does);
        let moved = has_cursor(self.pid).map_or("nothing".into(), |el| words(&el, "AXDescription"));
        let back = if puts { self.back(&left) } else { "left alone".into() };
        pause(400);
        let front = form::front() == Some(self.theirs);
        let before = text(&truly);
        let heard = told().split_off(had);
        bring(self.pid);
        pause(300);
        key(K, CGEventFlags::empty());
        pause(500);
        println!(
            "BACK {} {place:?} {does:?} puts {puts}: named {:?}, {}; {done}; cursor then in {moved:?}; {back}; theirs still in front {front}; their text {:?} then {before:?}; the page heard {heard:?}; after their k: {}, {:?} at {:?}",
            self.name,
            left.named,
            left.says,
            left.text,
            self.texts(&truly),
            has_cursor(self.pid).map(|e| words(&e, "AXRole")),
            range(&truly),
        );
    }

    /// The cursor into our field, a key, and the cursor back, as one step. `wait` is how long after the key, or nothing: until our field
    /// shows it.
    fn key_between(&self, place: Place, wait: Option<u64>, busy: bool) {
        let truly = self.leaves(place);
        let city = self.part("City");
        let left = self.left(&truly);
        if busy {
            self.does(Does::Buy);
            let el = self.part("Busy");
            // SAFETY: any name may be given.
            unsafe { el.perform_action(&CFString::from_static_str("AXPress")) };
            pause(60);
        }
        let had = told().len();
        let began = clock::now();
        set(&city, "AXFocused", CFBoolean::new(true));
        let there = clock::now().since(began);
        let source = CGEventSource::new(CGEventSourceStateID::Private);
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(source.as_deref(), A, down);
            CGEvent::post_to_pid(self.pid as i32, event.as_deref());
        }
        let sent = clock::now();
        match wait {
            Some(ms) => pause(ms),
            None => {
                while text(&city).is_empty() && clock::now().since(sent) < Duration::from_secs(1) {
                    pause(5);
                }
            }
        }
        let waited = clock::now().since(sent);
        let back = self.back(&left);
        pause(900);
        println!(
            "KEY {} {place:?} wait {wait:?} busy {busy}: cursor there in {there:?}, waited {waited:?}, {back}; {}; the page heard {:?}",
            self.name,
            self.texts(&truly),
            told().split_off(had)
        );
    }
}

fn part(name: &'static str, part: &str, port: u16, theirs: &form::Form) -> usize {
    ends(name);
    let had = told().len();
    shows(name, &format!("http://127.0.0.1:{port}/page"));
    let end = clock::now() + Duration::from_secs(45);
    while !told()[had..].iter().any(|t| t == "up") {
        assert!(clock::now() < end, "{name}: the page didn't come: {:?}", told());
        pause(50);
    }
    let pid = form::wait("the browser in front", || form::front().filter(|f| *f != theirs.theirs));
    pause(1500);
    placed::placed(pid, "Page", 40.0);
    // Its pages are told only once someone asks for them.
    // Let go of, it would put them to rest again.
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    println!("       {name}: {:.700}", engine.look(&call(), Some(name), None, None).text);
    let tab = Tab { name, pid, theirs: theirs.theirs };
    if part == "names" {
        for place in [Place::MineMiddle, Place::RichMiddle, Place::BarEnd, Place::Find] {
            tab.names(place, &engine);
        }
    } else if part == "marks" {
        for chooses in [true, false] {
            for place in [Place::MineMiddle, Place::MineMiddle, Place::RichMiddle, Place::BarEnd] {
                tab.marks(place, chooses);
            }
        }
    } else if part == "back" {
        for place in PLACES {
            tab.round(place, Does::Nothing, false);
            for does in [Does::ValueAlone, Does::CursorThenValue, Does::Buy] {
                tab.round(place, does, true);
            }
        }
        for does in [Does::RichAlone, Does::RichWithCursor, Does::ChosenTextAlone] {
            tab.round(Place::MineMiddle, does, true);
        }
        // What no put-back is needed for shows only without one.
        for does in [Does::ValueAlone, Does::RichAlone, Does::ChosenTextAlone] {
            for place in [Place::MineMiddle, Place::BarEnd] {
                tab.round(place, does, false);
            }
        }
    } else {
        for place in [Place::BarEnd, Place::MineMiddle] {
            for (wait, busy) in
                [(Some(0), false), (Some(100), false), (None, false), (Some(0), true), (None, true)]
            {
                for _ in 0..3 {
                    tab.key_between(place, wait, busy);
                }
            }
        }
    }
    drop(engine);
    0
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
        for (name, parts) in
            [("Google Chrome", &["names", "key", "back"][..]), ("Safari", &["names", "marks"][..])]
        {
            for &what in parts {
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
