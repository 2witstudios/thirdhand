//! Measuring only: what a page's drop-down list (`<select>`) tells while it is shut, and what it does when it is opened from behind.
use std::process::Command;
use std::ptr::NonNull;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use hands::App;
use mac_hands::{Mac, front};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGSize,
};
use objc2_core_graphics::{
    CGEvent, CGEventSource, CGEventSourceStateID, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer,
    kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};

use super::{lines, named, until};

#[allow(dead_code)]
#[path = "raw.rs"]
mod raw;

type El = CFRetained<AXUIElement>;

pub(super) const PAGE: &str = r#"<!doctype html><title>Selects</title>
<label>Size <select id=s></select></label><button id=again>Again</button><p id=done>Done: nothing</p>
<script>
const all = [];
for (const name of ["Birch", "Cedar", "Delete the order"]) s.append(new Option(name));
const say = what => { all.push(what); done.textContent = "Done: " + all.join(", ") + "; it is " + s.selectedIndex + " " + s.value; };
for (const e of ["input", "change", "focus", "blur", "keydown", "mousedown", "click"]) s.addEventListener(e, () => say(e));
again.onclick = () => { all.length = 0; s.selectedIndex = 0; done.textContent = "Done: nothing"; };
</script>"#;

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
    let Some(all) = get(el, "AXChildren").1.and_then(|v| v.downcast::<CFArray>().ok()) else { return Vec::new() };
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
        let _ = if actions { el.copy_action_names(NonNull::from(&mut out)) } else { el.copy_attribute_names(NonNull::from(&mut out)) };
        NonNull::new(out.cast_mut()).map(|p| CFRetained::cast_unchecked::<CFArray<CFString>>(CFRetained::from_raw(p)))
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
        let beside = kids(whole).into_iter().filter(|k| text(k, "AXRole").as_deref() == Some("AXMenu")).collect();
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
        let name = w.get(name).and_then(|n| Some(n.downcast_ref::<CFString>()?.to_string())).unwrap_or_default();
        Some((number(id)?, number(level)?, number(owner)?, name)).filter(|(_, level, ..)| *level > 0)
    };
    all.iter().filter_map(|w| of(&w)).collect()
}

fn place(el: &AXUIElement) -> Option<(CGPoint, CGSize)> {
    let (mut at, mut size) = (CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
    let (a, b) = (get(el, "AXPosition").1?.downcast::<AXValue>().ok()?, get(el, "AXSize").1?.downcast::<AXValue>().ok()?);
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

/// Does something to the list from another thread, since a browser may answer only once the list is shut.
fn opens(pid: i32, how: &'static str) -> Instant {
    let (ready, go) = channel();
    std::thread::spawn(move || {
        let mine = raw::find(pid, "AXPopUpButton", "Size").expect("no list");
        // SAFETY: takes any time.
        let _ = unsafe { mine.set_messaging_timeout(3.0) };
        ready.send(Instant::now()).unwrap();
        if how == "AXExpanded" {
            // SAFETY: a yes, where the app may say no.
            let _ = unsafe { mine.set_attribute_value(&CFString::from_static_str(how), CFBoolean::new(true)) };
        } else {
            does(&mine, how);
        }
    });
    go.recv().unwrap()
}

pub(super) fn tries(browser: &str, mac: &Mac, app: &App, page: &dyn Fn(&str)) {
    let pid = i32::try_from(app.run).unwrap();
    page("selects");
    until(mac, app, "the page with a list", |v| !v.loading && named(v, "Again").is_some());
    // SAFETY: takes any number, and what it gives may be told how long to wait.
    let whole = unsafe { AXUIElement::new_application(pid) };
    let _ = unsafe { whole.set_messaging_timeout(1.0) };
    let done = || {
        wait(500);
        let view = until(mac, app, "the page", |v| lines(v).iter().any(|l| l.contains("Done: ")));
        lines(&view).iter().find_map(|l| Some(l.split_once("Done: ")?.1.to_owned())).unwrap()
    };
    let select = || {
        let el = raw::find(pid, "AXPopUpButton", "Size").expect("no list");
        // SAFETY: as above.
        let _ = unsafe { el.set_messaging_timeout(1.0) };
        el
    };
    let again = || {
        escape(pid);
        wait(300);
        raw::press(&raw::find(pid, "AXButton", "Again").expect("no button"));
        wait(300);
    };
    let front = |name: &str| {
        assert!(Command::new("open").args(["-a", name]).status().unwrap().success());
        wait(1500);
    };
    front("TextEdit");
    println!("       PROBE {browser} behind {:?}, its own number is {pid}", front::now().app);

    // Where the list shows up, by every way to open it.
    for where_ in ["behind", "in front"] {
        if where_ == "in front" {
            front(browser);
        }
        for how in ["AXPress", "AXShowMenu", "AXExpanded"] {
            again();
            let before = above();
            let el = select();
            let (p, s) = place(&el).unwrap();
            opens(pid, how);
            wait(700);
            let new: Vec<_> = above().into_iter().filter(|w| !before.contains(w)).collect();
            println!("       PROBE {browser} {where_}, {how}: front {:?}, windows that came {new:?}, options {}", front::now().app, menu(&whole, &el).is_some());
            for down in [0.0, 25.0, 45.0] {
                let hit = at(&whole, p.x + 15.0, p.y + s.height / 2.0 + down);
                println!("       PROBE   {down} below it: {:?}", hit.map(|h| (text(&h, "AXRole"), called(&h))));
            }
            let on = get(&whole, "AXFocusedUIElement").1.and_then(|v| v.downcast::<AXUIElement>().ok());
            println!("       PROBE   the cursor: {:?}; the page: {}", on.map(|h| (text(&h, "AXRole"), called(&h))), done());
        }
        again();
    }
    front("TextEdit");

    // By keys, while it is shut.
    for (key, name) in [(8, "c"), (125, "down")] {
        again();
        // SAFETY: a yes, where the app may say no.
        let set = unsafe { select().set_attribute_value(&CFString::from_static_str("AXFocused"), CFBoolean::new(true)) };
        wait(300);
        press_key(pid, key);
        wait(300);
        println!("       PROBE {browser}, the key {name} from behind, focus {}: open {}, the page: {}", set.0, menu(&whole, &select()).is_some(), done());
    }
    if menu_never(browser) {
        return;
    }
    for n in 0..20 {
        again();
        let el = select();
        let from = opens(pid, "AXPress");
        let mut seen = None;
        while seen.is_none() && ms(from) < 2000 {
            seen = menu(&whole, &el).map(|m| (ms(from), m));
            wait(1);
        }
        let Some((came, (place, menu_el, options))) = seen else {
            println!("       PROBE {browser} {n}: no options in 2 s");
            continue;
        };
        let cedar = options.iter().find(|o| called(o) == "Cedar").unwrap();
        // While it is open; or first shut, by its own word or by the key, and pressed a while later.
        let how = if n < 6 { "AXPress on Cedar" } else if n < 14 { "AXCancel" } else { "Escape" };
        let act = Instant::now();
        let said = match n {
            0..6 => does(cedar, "AXPress"),
            6..14 => does(&menu_el, "AXCancel"),
            _ => {
                escape(pid);
                0
            }
        };
        let answered = ms(act);
        while menu(&whole, &el).is_some() && ms(act) < 1500 {
            wait(1);
        }
        let gone = ms(act);
        let front = front::now().app;
        let first = done();
        println!("       PROBE {browser} {n}: {:?} {place} after {came} ms; {how} said {said} after {answered} ms, gone after {gone} ms; front {front:?}; the page: {first}", options.iter().map(|o| called(o)).collect::<Vec<_>>());
        if n >= 6 {
            wait(1000);
            let held = called(cedar);
            let said = does(cedar, "AXPress");
            println!("       PROBE   the held one says “{held}”, pressed while it is shut: {said}; open {}; the page: {}", menu(&whole, &el).is_some(), done());
        }
    }
}

/// Safari told no options in the run before (52571909692).
fn menu_never(browser: &str) -> bool {
    browser == "Safari"
}

fn escape(pid: i32) {
    press_key(pid, 53);
}

fn press_key(pid: i32, key: u16) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), key, down);
        CGEvent::post_to_pid(pid, key.as_deref());
    }
}
