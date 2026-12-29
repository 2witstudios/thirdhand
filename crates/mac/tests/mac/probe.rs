//! Measuring only: what a page's drop-down list (`<select>`) tells while it is shut, and what it does when it is opened from behind.
#![allow(dead_code, unused_variables, unused_imports, clippy::undocumented_unsafe_blocks)]
use std::process::Command;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use hands::App;
use mac_hands::{Mac, front};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGEvent, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType, CGMouseButton,
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowBounds,
    kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};

use super::{lines, named, until};

#[allow(dead_code)]
#[path = "hardware.rs"]
mod hardware;
#[allow(dead_code)]
#[path = "raw.rs"]
mod raw;

type El = CFRetained<AXUIElement>;

fn get(el: &AXUIElement, name: &'static str) -> (String, Option<CFRetained<CFType>>) {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    let (error, value) = unsafe {
        let error = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        (error, NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)))
    };
    (format!("{:?}", error.0), value)
}

fn text(el: &AXUIElement, name: &'static str) -> Option<String> {
    Some(get(el, name).1?.downcast_ref::<CFString>()?.to_string())
}

fn kids(el: &AXUIElement) -> Vec<El> {
    let Some(all) = get(el, "AXChildren").1.and_then(|v| v.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    let one = |n| {
        // SAFETY: a list of elements, and one of those in it, kept for longer than the list is.
        unsafe { NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p)) }
    };
    (0..all.count()).filter_map(one).collect()
}

fn names(el: &AXUIElement, actions: bool) -> Vec<String> {
    let mut out: *const CFArray = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us: a list of names.
    let all = unsafe {
        let _ = if actions {
            el.copy_action_names(NonNull::from(&mut out))
        } else {
            el.copy_attribute_names(NonNull::from(&mut out))
        };
        NonNull::new(out.cast_mut())
            .map(|p| CFRetained::cast_unchecked::<CFArray<CFString>>(CFRetained::from_raw(p)))
    };
    all.map(|all| all.iter().map(|n| n.to_string()).collect()).unwrap_or_default()
}

fn can_be_set(el: &AXUIElement) -> Vec<String> {
    let set = |name: &String| {
        let mut yes = 0;
        // SAFETY: the place is ours to write to.
        let _ = unsafe { el.is_attribute_settable(&CFString::from_str(name), NonNull::from(&mut yes)) };
        yes != 0
    };
    names(el, false).into_iter().filter(set).collect()
}

fn tells(el: &AXUIElement, depth: usize) {
    let of = |name| text(el, name).unwrap_or_default();
    println!(
        "       PROBE   {}{} “{}” value “{}”; does {:?}; can be set {:?}",
        "  ".repeat(depth),
        of("AXRole"),
        raw::title(el),
        of("AXValue"),
        names(el, true),
        can_be_set(el)
    );
    if depth < 4 {
        kids(el).iter().for_each(|k| tells(k, depth + 1));
    }
}

fn does(el: &AXUIElement, action: &'static str) -> i32 {
    // SAFETY: any name may be given. One that it doesn't know is refused.
    unsafe { el.perform_action(&CFString::from_static_str(action)) }.0
}

fn all_in(el: &AXUIElement, role: &str, depth: usize, into: &mut Vec<El>) {
    for k in kids(el) {
        if text(&k, "AXRole").as_deref() == Some(role) {
            into.push(k);
        } else if depth > 0 {
            all_in(&k, role, depth - 1, into);
        }
    }
}

/// What it is called: Chrome's options have it as their value.
fn called(el: &AXUIElement) -> String {
    Some(raw::title(el)).filter(|t| !t.is_empty()).or_else(|| text(el, "AXValue")).unwrap_or_default()
}

/// The menu that has the options now, where it was found, and they.
fn menu(whole: &AXUIElement, select: &AXUIElement) -> Option<(&'static str, El, Vec<El>)> {
    let full = |place, all: Vec<El>| {
        all.into_iter().find_map(|m| {
            let has = kids(&m);
            has.iter().any(|o| called(o) == "Cedar").then_some((place, m, has))
        })
    };
    let mut inside = Vec::new();
    all_in(select, "AXMenu", 1, &mut inside);
    full("in the select", inside).or_else(|| {
        let beside =
            kids(whole).into_iter().filter(|k| text(k, "AXRole").as_deref() == Some("AXMenu")).collect();
        full("in the app", beside)
    })
}

/// All windows above the ordinary ones: the number, the level and whose.
fn above() -> Vec<(i64, i64, i64, String)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionAll, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    let of = |w: &CFDictionary<CFString, CFType>| {
        let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        // SAFETY: names that the system defines and never changes.
        let (id, level, owner, name) =
            unsafe { (kCGWindowNumber, kCGWindowLayer, kCGWindowOwnerPID, kCGWindowOwnerName) };
        let name =
            w.get(name).and_then(|n| Some(n.downcast_ref::<CFString>()?.to_string())).unwrap_or_default();
        Some((number(id)?, number(level)?, number(owner)?, name)).filter(|(_, level, ..)| *level > 0)
    };
    all.iter().filter_map(|w| of(&w)).collect()
}

fn place(el: &AXUIElement) -> Option<(CGPoint, CGSize)> {
    let (mut at, mut size) = (CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
    let (a, b) = (
        get(el, "AXPosition").1?.downcast::<AXValue>().ok()?,
        get(el, "AXSize").1?.downcast::<AXValue>().ok()?,
    );
    // SAFETY: the places are ours to write to, and of the sort that is asked for.
    unsafe {
        a.value(AXValueType::CGPoint, NonNull::from(&mut at).cast());
        b.value(AXValueType::CGSize, NonNull::from(&mut size).cast());
    }
    Some((at, size))
}

fn at(whole: &AXUIElement, x: f64, y: f64) -> Option<El> {
    let mut out: *const AXUIElement = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = whole.copy_element_at_position(x as f32, y as f32, NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn ms(from: Instant) -> u128 {
    from.elapsed().as_millis()
}

fn wait(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// The list this browser has on the screen now, if any, and where. Only what is really on the screen counts: macOS lists a window also
/// before it is shown and after it is gone.
fn stands(pid: i32) -> Option<CGRect> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().find_map(|w| {
        let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        // SAFETY: names that the system defines and never changes.
        let (level, owner, bounds) = unsafe { (kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds) };
        if number(level)? != 101 || number(owner)? != i64::from(pid) {
            return None;
        }
        let (bounds, mut at) = (w.get(bounds)?, CGRect::default());
        // SAFETY: the system made the dictionary, and the place is ours.
        unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref(), &raw mut at) }.then_some(at)
    })
}

/// Looks at the screen all the time, and keeps when a list came and when it went.
struct Watch(Arc<AtomicBool>, JoinHandle<Vec<(Instant, bool)>>);

impl Watch {
    fn new(pid: i32) -> Watch {
        let end = Arc::new(AtomicBool::new(false));
        let ends = end.clone();
        Watch(
            end,
            std::thread::spawn(move || {
                let (mut all, mut was) = (Vec::new(), false);
                while !ends.load(Ordering::Relaxed) {
                    let is = stands(pid).is_some();
                    if is != was {
                        all.push((Instant::now(), is));
                        was = is;
                    }
                    wait(1);
                }
                all
            }),
        )
    }

    fn told(self, from: Instant) -> String {
        self.0.store(true, Ordering::Relaxed);
        let all = self.1.join().unwrap();
        let ms = |at: Instant| at.saturating_duration_since(from).as_millis();
        let line = all.iter().map(|(at, on)| format!("{} {}", if *on { "came" } else { "went" }, ms(*at)));
        let stood: u128 = all.chunks(2).filter(|c| c.len() == 2).map(|c| (c[1].0 - c[0].0).as_millis()).sum();
        format!("stood {stood} ms ({})", line.collect::<Vec<_>>().join(", "))
    }
}

/// What the person does meanwhile, in their own app that is in front.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    Letter,
    Return,
    /// In their text, where no list is.
    Beside,
    /// Where the list stands, on its last option.
    Over,
}

/// What is done with the list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    /// Not opened at all.
    Not,
    /// This option is pressed while it stands.
    Open(&'static str),
    /// Shut with Escape once it is really on the screen, and then this option, if any, is pressed.
    Escape(Option<&'static str>),
    /// Shut with the list's own action, and then the same.
    Cancel(Option<&'static str>),
}

/// The person's app, with a text in it.
struct Theirs {
    pid: i32,
    text: El,
}

impl Theirs {
    fn new(browser: &str, over: (CGPoint, CGSize)) -> Theirs {
        let file = std::env::temp_dir().join(format!("theirs-{}.txt", browser.len()));
        std::fs::write(
            &file,
            format!("{}\n", "their words and no others in this line of it ".repeat(3)).repeat(30),
        )
        .unwrap();
        assert!(Command::new("open").args(["-a", "TextEdit"]).arg(&file).status().unwrap().success());
        wait(3000);
        let pid = Command::new("pgrep").args(["-nx", "TextEdit"]).output().unwrap().stdout;
        let pid = String::from_utf8(pid).unwrap().trim().parse().unwrap();
        // SAFETY: takes any number.
        let app = unsafe { AXUIElement::new_application(pid) };
        let window = kids(&app).into_iter().find(|w| {
            text(w, "AXRole").as_deref() == Some("AXWindow")
                && raw::title(w).contains(&format!("theirs-{}", browser.len()))
        });
        let window = window.expect("no window of theirs");
        let mut to = CGPoint::new(over.0.x - 30.0, over.0.y + over.1.height + 4.0);
        let mut size = CGSize::new(720.0, 420.0);
        // SAFETY: a point and a size, each given as what it is.
        unsafe {
            let to = AXValue::new(AXValueType::CGPoint, NonNull::from(&mut to).cast()).unwrap();
            let size = AXValue::new(AXValueType::CGSize, NonNull::from(&mut size).cast()).unwrap();
            let _ = window.set_attribute_value(&CFString::from_static_str("AXPosition"), &to);
            let _ = window.set_attribute_value(&CFString::from_static_str("AXSize"), &size);
        }
        wait(500);
        let mut areas = Vec::new();
        all_in(&window, "AXTextArea", 3, &mut areas);
        let text = areas.into_iter().next().expect("no text of theirs");
        println!("       PROBE their text is at {:?}", place(&text));
        Theirs { pid, text }
    }

    /// How many letters it has, and where the cursor is.
    fn now(&self) -> (usize, isize) {
        let mut range = [0isize; 2];
        if let Some(v) = get(&self.text, "AXSelectedTextRange").1.and_then(|v| v.downcast::<AXValue>().ok()) {
            // SAFETY: a range is two such numbers, and the kind is checked by the call.
            unsafe { v.value(AXValueType::CFRange, NonNull::from(&mut range).cast()) };
        }
        (text(&self.text, "AXValue").unwrap_or_default().chars().count(), range[0])
    }

    /// A place in one of its lines, well to the right of any short list.
    fn line(&self, n: usize) -> CGPoint {
        let (at, size) = place(&self.text).expect("their text has no place");
        // It is as high as all its lines, of which the first are in sight.
        CGPoint::new(at.x + size.width - 120.0, at.y + 60.0 + 14.0 * n as f64)
    }
}

fn click(to: CGPoint) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for kind in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(source.as_deref(), kind, to, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        wait(10);
    }
}

/// All options, also those in groups.
fn options(menu: &AXUIElement) -> Vec<(String, El)> {
    let mut all = Vec::new();
    all_in(menu, "AXMenuItem", 2, &mut all);
    all.into_iter().map(|o| (called(&o), o)).collect()
}

/// The menu of this list, once it tells more than one option.
fn finds(whole: &AXUIElement, el: &AXUIElement, from: Instant) -> Option<(El, Vec<(String, El)>)> {
    let (p, s) = place(el)?;
    while ms(from) < 2000 {
        let mut inside = Vec::new();
        all_in(el, "AXMenu", 0, &mut inside);
        let hit = || {
            let mut up = at(whole, p.x + 15.0, p.y + s.height / 2.0)?;
            for _ in 0..4 {
                if text(&up, "AXRole").as_deref() == Some("AXMenu") {
                    return Some(up);
                }
                up = get(&up, "AXParent").1?.downcast::<AXUIElement>().ok()?;
            }
            None
        };
        for menu in inside.into_iter().chain(hit()) {
            let all = options(&menu);
            if all.len() > 1 {
                return Some((menu, all));
            }
        }
        wait(1);
    }
    None
}

fn opens_it(pid: i32, name: &'static str) -> Instant {
    let (ready, go) = channel();
    std::thread::spawn(move || {
        let mine = raw::find(pid, "AXPopUpButton", name).expect("no list");
        // SAFETY: takes any time.
        let _ = unsafe { mine.set_messaging_timeout(3.0) };
        ready.send(Instant::now()).unwrap();
        does(&mine, "AXPress");
    });
    go.recv().unwrap()
}

fn escape(pid: i32) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), 53, down);
        CGEvent::post_to_pid(pid, key.as_deref());
    }
}

fn presses(pid: i32, name: &str) {
    raw::press(&raw::find(pid, "AXButton", name).expect("no button"));
}

/// Its id, what it is on the page, and whether `choose` is tried on it too.
const KINDS: [(&str, &str, bool); 12] = [
    ("plain", "<label>Kind plain <select id=k-plain><option>Birch<option>Cedar</select></label>", false),
    ("tab", "<label>Kind tab <select id=k-tab role=tab><option>Birch<option>Cedar</select></label>", false),
    (
        "checkbox",
        "<label>Kind checkbox <select id=k-checkbox role=checkbox><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "radio",
        "<label>Kind radio <select id=k-radio role=radio><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "switch",
        "<label>Kind switch <select id=k-switch role=switch><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "textbox",
        "<label>Kind textbox <select id=k-textbox role=textbox><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "option",
        "<label>Kind option <select id=k-option role=option><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "treeitem",
        "<label>Kind treeitem <select id=k-treeitem role=treeitem><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "menuitem",
        "<label>Kind menuitem <select id=k-menuitem role=menuitem><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "link",
        "<label>Kind link <select id=k-link role=link><option>Birch<option>Cedar</select></label>",
        false,
    ),
    (
        "none",
        "<label>Kind none <select id=k-none role=none><option>Birch<option>Cedar</select></label>",
        false,
    ),
    ("end", "<a id=k-end href='#there'>Kind end</a>", false),
];

pub(super) fn page() -> String {
    let all: String = KINDS.iter().map(|(_, html, _)| format!("<div>{html}</div>\n")).collect();
    format!(
        "<!doctype html><title>Kinds</title><p id=done>Done: nothing</p>{all}<script>
const say = what => {{ done.textContent = 'Done: ' + what; }};
for (const k of document.querySelectorAll('[id^=k-]')) {{ for (const e of ['click', 'change', 'focus', 'keydown']) k.addEventListener(e, () => say(done.textContent.slice(6).slice(-60) + '; ' + e + ' ' + k.id + ' ' + (k.value ?? ''))); }}
</script>"
    )
}

/// All things of the page by their id there.
fn by_id(el: &AXUIElement, depth: usize, into: &mut Vec<(String, El)>) {
    for k in kids(el) {
        let role = text(&k, "AXRole").unwrap_or_default();
        if role == "AXMenuBar" {
            continue;
        }
        if let Some(id) = text(&k, "AXDOMIdentifier").filter(|id| id.starts_with("k-")) {
            into.push((id[2..].to_owned(), k.clone()));
        }
        if depth > 0 {
            by_id(&k, depth - 1, into);
        }
    }
}

fn shows(value: &CFType) -> String {
    if let Some(t) = value.downcast_ref::<CFString>() {
        return format!("“{t}”");
    }
    if let Some(b) = value.downcast_ref::<CFBoolean>() {
        return b.as_bool().to_string();
    }
    if let Some(n) = value.downcast_ref::<CFNumber>() {
        return format!("{:?}", n.as_f64());
    }
    if let Some(all) = value.downcast_ref::<CFArray>() {
        return format!("[{}]", all.count());
    }
    "…".to_owned()
}

/// Everything it says of itself.
fn all_of_it(el: &AXUIElement) -> String {
    let mut asked = names(el, false);
    asked.extend(["AXValue", "AXExpanded", "AXHasPopup", "AXPopupValue", "AXSubrole"].map(String::from));
    asked.sort();
    asked.dedup();
    let one = |name: &String| {
        let mut out: *const CFType = std::ptr::null();
        // SAFETY: the place is ours to write to, and what it is given belongs to us.
        let (error, value) = unsafe {
            let error = el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out));
            (error, NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)))
        };
        match value {
            Some(v) => format!("{name}={}", shows(&v)),
            None => format!("{name}!{}", error.0),
        }
    };
    let dull = ["AXTopLevelUIElement", "AXWindow", "AXParent", "AXFrame", "AXPosition", "AXSize"];
    asked.iter().filter(|n| !dull.contains(&n.as_str())).map(one).collect::<Vec<_>>().join(" ")
}

struct Nobody;

impl engine::guard::Ask for Nobody {
    fn ask(&self, _: &engine::guard::Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
        engine::guard::Said::No
    }
}

pub(super) fn tries(browser: &str, mac: &Mac, app: &App, open: &dyn Fn(&str)) {
    let pid = i32::try_from(app.run).unwrap();
    open("kinds");
    until(mac, app, "the page of kinds", |v| !v.loading && lines(v).iter().any(|l| l.contains("Kind end")));
    // SAFETY: takes any number, and what it gives may be told how long to wait.
    let whole = unsafe { AXUIElement::new_application(pid) };
    let _ = unsafe { whole.set_messaging_timeout(1.0) };
    assert!(Command::new("open").args(["-a", "TextEdit"]).status().unwrap().success());
    wait(2000);
    let mut all = Vec::new();
    by_id(&whole, 40, &mut all);
    let of = |name: &str| all.iter().find(|(id, _)| id == name).map(|(_, el)| el);
    for (name, ..) in KINDS {
        let Some(el) = of(name) else {
            println!("       PROBE {browser} | {name} | it isn't told");
            continue;
        };
        println!(
            "       PROBE {browser} | {name} | {} | does {:?} | can be set {:?} | inside {:?}",
            all_of_it(el),
            names(el, true),
            can_be_set(el),
            kids(el).iter().map(|k| text(k, "AXRole").unwrap_or_default()).collect::<Vec<_>>()
        );
    }
    let view = until(mac, app, "the page of kinds", |_| true);
    for line in lines(&view).iter().filter(|l| l.contains("Kind ")) {
        println!("       PROBE {browser} | told: {line}");
    }
    let engine = engine::Engine::new(Arc::new(Mac::default()), engine::Limits::default());
    for (name, _, chooses) in KINDS {
        for choose in [false, true].into_iter().take(1 + usize::from(chooses)) {
            let target = format!("Kind {name}");
            let step = if choose {
                serde_json::json!([{ "do": "choose", "target": target, "text": "Cedar" }])
            } else {
                serde_json::json!([{ "do": "click", "target": target }])
            };
            let caller = engine::rules::Caller::at(engine::rules::Level::Full);
            let call = engine::Call { caller, person: &Nobody, cancelled: &|| false };
            let (from, watch) = (Instant::now(), Watch::new(pid));
            let said = engine.act(&call, browser, &step).text;
            let took = ms(from);
            // One of them is left alone for longer, to see whether it goes by itself.
            wait(if name == "sel" { 4000 } else { 700 });
            let left = stands(pid).is_some();
            let stood = watch.told(from);
            if left {
                escape(pid);
                wait(600);
            }
            let view = until(mac, app, "the page", |_| true);
            let did = lines(&view).iter().find_map(|l| Some(l.split_once("Done: ")?.1.to_owned()));
            println!(
                "       PROBE {browser} | {} {name} | list window: {stood}{} | after {took} ms: {} | the page: {did:?}{}",
                if choose { "choose" } else { "click" },
                if left { " AND IS STILL THERE" } else { "" },
                said.replace('\n', " / ").chars().take(330).collect::<String>(),
                if front::now().app == Some(app.run) { " | THE BROWSER HAS THE FRONT" } else { "" }
            );
            if front::now().app == Some(app.run) {
                let _ = Command::new("open").args(["-a", "TextEdit"]).status();
                wait(1500);
            }
        }
    }
    // What an agent hears of a letter that chooses, and of a key that is refused.
    assert!(Command::new("open").args(["-a", browser]).status().unwrap().success());
    wait(1500);
    for key in ["c", "end", "down"] {
        let view = until(mac, app, "the list", |v| v.controls.iter().any(|c| c.label == "Kind plain"));
        let c = view.controls.iter().find(|c| c.label == "Kind plain").unwrap().clone();
        let focused = super::act(mac, app, &view, hands::Action::Focus(c));
        wait(300);
        let caller = engine::rules::Caller::at(engine::rules::Level::Full);
        let call = engine::Call { caller, person: &Nobody, cancelled: &|| false };
        let said = engine.act(&call, browser, &serde_json::json!([{ "do": "press", "target": key }])).text;
        wait(300);
        let view = until(mac, app, "the list", |v| v.controls.iter().any(|c| c.label == "Kind plain"));
        let now = view.controls.iter().find(|c| c.label == "Kind plain").map(|c| c.value.clone());
        println!(
            "       PROBE {browser} | agent presses {key} | focus {focused:?} | list {} | shows {now:?} | hears: {}",
            if stands(pid).is_some() { "STANDS" } else { "no" },
            said.replace('\n', " / ")
        );
    }
}

/// Each key with the cursor on the browser's own list: does the list come, from behind and in front?
pub(super) fn keys(browser: &str, mac: &Mac, app: &App) {
    const KEYS: [(&str, u16, bool); 12] = [
        ("space", 49, false),
        ("down", 125, false),
        ("up", 126, false),
        ("return", 36, false),
        ("c", 8, false),
        ("left", 123, false),
        ("right", 124, false),
        ("home", 115, false),
        ("end", 119, false),
        ("pagedown", 121, false),
        ("f4", 118, false),
        ("alt+down", 125, true),
    ];
    let pid = i32::try_from(app.run).unwrap();
    // SAFETY: takes any number.
    let whole = unsafe { AXUIElement::new_application(pid) };
    let some =
        |name| KEYS.iter().filter(|k| ["space", "down", "return"].contains(&k.0)).map(move |k| (name, *k));
    let tries = KEYS.iter().map(|k| ("Kind sel", *k)).chain(some("Kind link")).chain(some("Kind menu"));
    for (front, (name, (key, code, alt))) in
        [false, true].into_iter().flat_map(|f| tries.clone().map(move |t| (f, t)))
    {
        let to = if front { browser } else { "TextEdit" };
        assert!(Command::new("open").args(["-a", to]).status().unwrap().success());
        wait(400);
        let view = until(mac, app, "the list", |v| v.controls.iter().any(|c| c.label == name));
        let c = view.controls.iter().find(|c| c.label == name).unwrap().clone();
        let focused = super::act(mac, app, &view, hands::Action::Focus(c.clone()));
        wait(200);
        let view = until(mac, app, "the list", |v| v.controls.iter().any(|c| c.label == name));
        let on = view.focus == Some(c.id);
        let was = c.value.clone();
        let (error, has) = get(&whole, "AXFocusedUIElement");
        let has = has.and_then(|v| v.downcast::<AXUIElement>().ok());
        let cursor = has.map(|el| {
            let of = |name| text(&el, name).unwrap_or_default();
            format!("{} “{}{}” {}", of("AXRole"), of("AXTitle"), of("AXDescription"), of("AXDOMIdentifier"))
        });
        let engines = view.controls.iter().find(|c| Some(c.id) == view.focus).cloned();
        let at = engines.clone().unwrap_or_else(|| c.clone());
        let chord = hands::Chord::parse(key).unwrap();
        let (from, watch) = (Instant::now(), Watch::new(pid));
        let hands = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            format!("{:?}", super::act(mac, app, &view, hands::Action::Keys(chord, Some(at.clone()))))
        }));
        let hands = hands.unwrap_or_else(|_| "the guard said no".to_owned());
        let sent = hands.starts_with("Ok");
        if !sent {
            let source = CGEventSource::new(CGEventSourceStateID::Private);
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
                if alt {
                    CGEvent::set_flags(event.as_deref(), objc2_core_graphics::CGEventFlags::MaskAlternate);
                }
                CGEvent::post_to_pid(pid, event.as_deref());
            }
        }
        wait(600);
        let left = stands(pid).is_some();
        let stood = watch.told(from);
        if left {
            escape(pid);
            wait(500);
        }
        let view = until(mac, app, "the list", |v| v.controls.iter().any(|c| c.label == name));
        let now = view.controls.iter().find(|c| c.label == name).map(|c| c.value.clone());
        let did = lines(&view).iter().find_map(|l| Some(l.split_once("Done: ")?.1.to_owned()));
        println!(
            "       PROBE {browser} | key {key} on {name} {} | focus {focused:?}, told there {on} ({:?}), macOS says {cursor:?} {error} | hands: {hands}{} | LIST {}: {stood} | {was} -> {now:?} | {did:?}{}",
            if front { "IN FRONT" } else { "behind" },
            engines.map(|c| c.line()),
            if sent { "" } else { ", so sent past them" },
            if left { "STANDS" } else { "no" },
            if (front::now().app == Some(app.run)) == front { "" } else { " | FRONT ISN'T AS WANTED" }
        );
    }
}
