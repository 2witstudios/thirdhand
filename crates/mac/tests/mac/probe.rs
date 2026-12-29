//! Measuring only: what a page's drop-down list (`<select>`) tells while it is shut, and what it does when it is opened from behind.
use std::process::Command;
use std::ptr::NonNull;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use hands::App;
use mac_hands::{Mac, front};
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID};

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
const say = what => { all.push(what); done.textContent = "Done: " + all.join(", ") + "; it is " + s.value; };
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

/// The menu that has the options now, and where it was found.
fn menu(whole: &AXUIElement, select: &AXUIElement) -> Option<(&'static str, El, Vec<El>)> {
    let options = |m: &El| kids(m).into_iter().filter(|o| !raw::title(o).is_empty()).collect::<Vec<_>>();
    let full = |place, all: Vec<El>| {
        all.into_iter().find_map(|m| {
            let has = options(&m);
            has.iter().any(|o| raw::title(o) == "Cedar").then_some((place, m, has))
        })
    };
    let mut inside = Vec::new();
    all_in(select, "AXMenu", 1, &mut inside);
    full("in the select", inside).or_else(|| {
        let beside = kids(whole).into_iter().filter(|k| text(k, "AXRole").as_deref() == Some("AXMenu")).collect();
        full("in the app", beside)
    }).or_else(|| {
        let on = get(whole, "AXFocusedUIElement").1?.downcast::<AXUIElement>().ok()?;
        full("with the cursor", vec![on])
    })
}

fn ms(from: Instant) -> u128 {
    from.elapsed().as_millis()
}

fn wait(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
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
        raw::press(&raw::find(pid, "AXButton", "Again").expect("no button"));
        wait(300);
    };
    assert!(Command::new("open").args(["-a", "TextEdit"]).status().unwrap().success());
    wait(1500);
    println!("       PROBE {browser} behind {:?}, its own number is {pid}: shut", front::now().app);
    tells(&select(), 0);

    println!("       PROBE {browser}: chosen while it is shut");
    let cedar = CFString::from_static_str("Cedar");
    // SAFETY: a text and a yes, where the app may say no.
    let set = |el: &AXUIElement, name, to: &CFType| unsafe { el.set_attribute_value(&CFString::from_static_str(name), to) }.0;
    println!("       PROBE   AXValue on it: {}, done: {}", set(&select(), "AXValue", &cedar), done());
    again();
    let mut items = Vec::new();
    for role in ["AXMenuItem", "AXStaticText"] {
        all_in(&select(), role, 3, &mut items);
    }
    for item in items {
        let name = raw::title(&item);
        println!("       PROBE   AXSelected on “{name}”: {}, done: {}", set(&item, "AXSelected", CFBoolean::new(true)), done());
        again();
        if !names(&item, true).is_empty() {
            println!("       PROBE   AXPress on “{name}”: {}, done: {}", does(&item, "AXPress"), done());
            does(&select(), "AXCancel");
            again();
        }
    }

    for n in 0..14 {
        again();
        let picks = n >= 8;
        let el = select();
        let (ready, go) = channel();
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let mine = raw::find(pid, "AXPopUpButton", "Size").expect("no list");
            // SAFETY: as above.
            let _ = unsafe { mine.set_messaging_timeout(3.0) };
            ready.send(()).unwrap();
            wait(100);
            let from = Instant::now();
            tell.send((from, None)).unwrap();
            let said = does(&mine, "AXPress");
            tell.send((from, Some((said, ms(from))))).unwrap();
        });
        go.recv().unwrap();
        let from = told.recv().unwrap().0;
        let mut seen = None;
        while seen.is_none() && ms(from) < 2000 {
            seen = menu(&whole, &el).map(|m| (ms(from), m));
            wait(1);
        }
        let Some((at, (place, menu_el, options))) = seen else {
            println!("       PROBE {browser} {n}: no menu with the options in 2 s; front {:?}; the press said {:?}", front::now().app, told.try_iter().last());
            if n == 0 {
                kids(&whole).iter().for_each(|k| println!("       PROBE   in the app: {:?} “{}”", text(k, "AXRole"), raw::title(k)));
                tells(&el, 0);
            }
            escape(pid);
            println!("       PROBE   after Escape: {}", done());
            continue;
        };
        let front_then = front::now().app;
        if n == 0 {
            tells(&menu_el, 1);
        }
        let shown: Vec<_> = options.iter().map(|o| raw::title(o)).collect();
        let act = Instant::now();
        let said = if picks {
            let item = options.iter().find(|o| raw::title(o) == "Cedar").unwrap();
            does(item, "AXPress")
        } else {
            does(&menu_el, "AXCancel")
        };
        let answered = ms(act);
        let mut escaped = None;
        while menu(&whole, &el).is_some() && ms(act) < 1500 {
            if ms(act) > 700 && escaped.is_none() {
                escaped = Some(ms(act));
                escape(pid);
            }
            wait(1);
        }
        let gone = ms(act);
        println!(
            "       PROBE {browser} {n}: {shown:?} {place} after {at} ms; {} said {said} after {answered} ms, gone after {gone} ms, Escape {escaped:?}; front {front_then:?}, then {:?}; the press said {:?}; done: {}",
            if picks { "AXPress on Cedar" } else { "AXCancel" },
            front::now().app,
            told.try_iter().last().and_then(|t| t.1),
            done()
        );
    }
}

fn escape(pid: i32) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), 53, down);
        CGEvent::post_to_pid(pid, key.as_deref());
    }
}
