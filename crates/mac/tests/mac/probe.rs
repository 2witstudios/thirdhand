//! Measuring only: what a page's drop-down list (`<select>`) tells while it is shut, and what it does when it is opened from behind.
#![allow(dead_code, unused_variables)]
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
<label>Size <select id=s></select></label><button id=swap>Swap</button>
<label>Long <select id=l><optgroup label="First half"></optgroup><optgroup label="Second half"></optgroup></select></label><button id=again>Again</button><p id=done>Done: nothing</p>
<script>
const all = [];
for (const name of ["Birch", "Cedar", "Delete the order"]) s.append(new Option(name));
const say = what => { all.push(what); done.textContent = "Done: " + all.join(", ") + "; it is " + s.selectedIndex + " " + s.value; };
for (const e of ["input", "change", "focus", "blur", "keydown", "mousedown", "click"]) s.addEventListener(e, () => say(e));
const sort = names => names.forEach(n => s.append([...s.options].find(o => o.value === n)));
swap.onclick = () => sort(["Delete the order", "Birch", "Cedar"]);
for (let n = 0; n < 300; n++) { const o = new Option("Row " + n); o.disabled = n === 7; l.children[n < 150 ? 0 : 1].append(o); }
l.onchange = () => { done.textContent = "Done: long " + l.selectedIndex + " " + l.value; };
again.onclick = () => { all.length = 0; sort(["Birch", "Cedar", "Delete the order"]); l.selectedIndex = 0; s.selectedIndex = 0; done.textContent = "Done: nothing"; };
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

    let list = |name: &'static str| {
        let el = raw::find(pid, "AXPopUpButton", name).expect("no list");
        // SAFETY: as above.
        let _ = unsafe { el.set_messaging_timeout(1.0) };
        el
    };
    let stands = || above().iter().any(|w| w.1 == 101 && w.2 == i64::from(pid));
    // Opens it, reads all names, and shuts it. What it held, and a line of times.
    let reads = |name: &'static str, by_key: bool| {
        let el = list(name);
        let (p, s) = place(&el).unwrap();
        let from = opens_it(pid, name);
        let (mut window, mut first) = (None, None);
        while first.is_none() && ms(from) < 2000 {
            if window.is_none() && stands() {
                window = Some(ms(from));
            }
            let mut inside = Vec::new();
            all_in(&el, "AXMenu", 0, &mut inside);
            first = inside.into_iter().find(|m| kids(m).len() > 1).or_else(|| {
                let hit = at(&whole, p.x + 15.0, p.y + s.height / 2.0)?;
                if text(&hit, "AXRole").as_deref() != Some("AXMenuItem") {
                    return None;
                }
                get(&hit, "AXParent").1?.downcast::<AXUIElement>().ok()
            });
        }
        let found = ms(from);
        let menu_el = first?;
        let held: Vec<(String, El)> = kids(&menu_el).into_iter().map(|o| (called(&o), o)).collect();
        let read = ms(from);
        let said = if by_key {
            escape(pid);
            0
        } else {
            does(&menu_el, "AXCancel")
        };
        while stands() && ms(from) < 3000 {
            wait(1);
        }
        let gone = ms(from);
        let line = format!("window after {window:?}, menu {found}, {} names {read}, window gone {gone} ms ({} said {said})", held.len(), if by_key { "Escape" } else { "AXCancel" });
        if stands() {
            escape(pid);
        }
        Some((held, line))
    };
    let ones = |held: &[(String, El)], name: &str| held.iter().find(|(n, _)| n == name).map(|(_, o)| o.clone());
    for n in 0..24 {
        again();
        let (by_key, what) = (n % 2 == 1, ["Cedar", "Birch", "Cedar, swapped"][n / 2 % 3]);
        let Some((held, line)) = reads("Size", by_key) else {
            println!("       PROBE {browser} {n}: no menu in 2 s");
            continue;
        };
        println!("       PROBE {browser} {n}: {line}; front {:?}", front::now().app);
        let before = done();
        if what.contains("swapped") {
            raw::press(&raw::find(pid, "AXButton", "Swap").expect("no button"));
            wait(500);
        }
        let Some(one) = ones(&held, what.split(',').next().unwrap()) else { continue };
        let now = called(&one);
        let from = Instant::now();
        let said = does(&one, "AXPress");
        let came = stands();
        println!("       PROBE   the page before: {before}; {what}: it says “{now}” now, pressed: {said} after {} ms, window {came}; the page: {}", ms(from), done());
    }
    for n in 0..4 {
        again();
        let Some((held, line)) = reads("Long", n % 2 == 1) else {
            println!("       PROBE {browser}, long {n}: no menu in 2 s");
            continue;
        };
        println!("       PROBE {browser}, long {n}: {line}");
        if n == 0 {
            for (_, o) in held.iter().take(10).chain(held.iter().skip(148).take(6)) {
                let on = get(o, "AXEnabled").1.and_then(|v| Some(v.downcast_ref::<CFBoolean>()?.as_bool()));
                println!("       PROBE   {:?} title {:?} value {:?} enabled {on:?}", text(o, "AXRole"), text(o, "AXTitle"), text(o, "AXValue"));
            }
        }
        for row in ["Row 250", "Row 7"] {
            let said = ones(&held, row).map(|o| does(&o, "AXPress"));
            println!("       PROBE   {row}, pressed while it is shut: {said:?}; the page: {}", done());
        }
    }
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

#[allow(dead_code)]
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
