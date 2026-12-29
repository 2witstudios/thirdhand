//! What macOS says of a window for files, asked past our hands: its button, and the names in it.

use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use engine::front::Borrowed;
use hands::Moment;
use mac_hands::{clock, front};
use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};

/// When the browser was in front, when its button that opens was awake, and when the front was back.
pub(crate) struct Times {
    over: Arc<AtomicBool>,
    told: JoinHandle<[Option<Moment>; 3]>,
}

impl Times {
    /// Looks every few milliseconds from now on.
    pub(crate) fn of(run: i32) -> Times {
        let over = Arc::new(AtomicBool::new(false));
        let done = over.clone();
        let told = std::thread::spawn(move || {
            let [mut came, mut awake, mut back] = [None; 3];
            // The rows and the page would take long.
            let skip = ["AXWebArea", "AXOutline", "AXList", "AXTable", "AXBrowser"];
            let button = find(run, "AXIdentifier", "OKButton", &skip);
            let its = u64::try_from(run).ok();
            while !done.load(Ordering::Relaxed) {
                let (now, there) = (clock::now(), front::now().app == its);
                if there {
                    came = came.or(Some(now));
                } else if came.is_some() {
                    back = back.or(Some(now));
                }
                let on = button.as_ref().and_then(|b| get(b, "AXEnabled")?.downcast::<CFBoolean>().ok());
                awake = awake.or(on.filter(|on| on.as_bool()).map(|_| clock::now()));
                std::thread::park_timeout(Duration::from_millis(5));
            }
            [came, awake, back]
        });
        Times { over, told }
    }

    /// Prints them for the one lending there was, from when the browser was called.
    pub(crate) fn tell(self, lent: &[Borrowed]) {
        self.over.store(true, Ordering::Relaxed);
        let [came, awake, back] = self.told.join().unwrap();
        let ([lent], Some(came), Some(back)) = (lent, came, back) else {
            return println!("       lent {} times: {came:?}, {awake:?}, {back:?}", lent.len());
        };
        // It says how long it took from the call until the front was back.
        let first = lent.took.saturating_sub(back.since(came));
        let awake = awake.map(|at| if at < came { first } else { first + at.since(came) });
        println!(
            "       lent: in front after {first:.0?}, awake after {awake:.0?}, back after {:.0?}",
            lent.took
        );
    }
}

/// Prints which window the one for files hangs on, by each way that macOS has to say so, and which one the page is in.
pub(crate) fn hangs(run: i32, when: &str) {
    let up = |el: &AXUIElement, what: &str| get(el, what).and_then(|v| v.downcast::<AXUIElement>().ok());
    let text = |el: &AXUIElement, what: &str| {
        get(el, what).and_then(|v| v.downcast::<CFString>().ok()).map_or("none".into(), |v| v.to_string())
    };
    let page = find(run, "AXRole", "AXWebArea", &[]).and_then(|page| up(&page, "AXWindow"));
    let panel = find(run, "AXIdentifier", "open-panel", &["AXWebArea"]);
    let button = find(run, "AXIdentifier", "OKButton", &["AXWebArea"]);
    for (what, el) in [("the window for files", &panel), ("its button", &button)] {
        let Some(el) = el else {
            println!("       {when}: {what} isn't there");
            continue;
        };
        for way in ["AXParent", "AXWindow", "AXTopLevelUIElement"] {
            let to = up(el, way).map(|to| {
                let same = |other: &Option<CFRetained<AXUIElement>>| other.as_ref() == Some(&to);
                let (panel, page) = (same(&panel), same(&page));
                format!(
                    "{} {:?}, itself {panel}, the page's {page}",
                    text(&to, "AXRole"),
                    text(&to, "AXTitle")
                )
            });
            println!(
                "       {when}: {what} ({}), {way}: {}",
                text(el, "AXRole"),
                to.unwrap_or("none".into())
            );
        }
    }
}

/// Prints what has the cursor in this app and what that is in, and tells whether that is a file's name: a field or an editor
/// that says so or is in a row.
pub(crate) fn focus(run: i32, when: &str) -> bool {
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let up = |el: &AXUIElement, what: &str| get(el, what).and_then(|v| v.downcast::<AXUIElement>().ok());
    let text =
        |el: &AXUIElement, what: &str| get(el, what)?.downcast::<CFString>().ok().map(|v| v.to_string());
    let (mut at, mut all, mut roles) = (up(&app, "AXFocusedUIElement"), Vec::new(), Vec::new());
    let mut file = false;
    while let Some(el) = at.filter(|_| all.len() < 12) {
        let told = ["AXRole", "AXIdentifier", "AXFilename", "AXValue", "AXSubrole"]
            .map(|what| text(&el, what).unwrap_or("-".into()));
        file |= told[2] != "-" || told[0] == "AXRow" || told[1] == "ShrinkToFit Text Field";
        roles.push(told[0].clone());
        all.push(told.join(" "));
        at = up(&el, "AXParent");
    }
    let writes = roles.first().is_some_and(|role| role.starts_with("AXText"));
    println!("       {when}, the cursor is in a name: {}: {}", writes && file, all.join(" < "));
    writes && file
}

/// Chooses "Rename" in the menu of this name, and tells whether it has one there.
pub(crate) fn rename(run: i32, name: &str) -> bool {
    click(run, name, 1, false);
    click(run, name, 1, true);
    std::thread::park_timeout(Duration::from_millis(500));
    let bar = ["AXWebArea", "AXMenuBar"];
    let Some(menu) = find(run, "AXRole", "AXMenu", &bar) else {
        println!("       no menu came");
        return false;
    };
    let text = |el: &AXUIElement| Some(get(el, "AXTitle")?.downcast::<CFString>().ok()?.to_string());
    println!("       its menu: {:?}", inside(&menu).iter().filter_map(|el| text(el)).collect::<Vec<_>>());
    let item = inside(&menu).into_iter().find(|el| text(el).is_some_and(|name| name.starts_with("Rename")));
    let renames = item.is_some();
    let (of, what) = if let Some(item) = item { (item, "AXPress") } else { (menu, "AXCancel") };
    // SAFETY: it takes a name and gives a number.
    println!("       {what}: {:?}", unsafe { of.perform_action(&CFString::from_str(what)) });
    std::thread::park_timeout(Duration::from_millis(1000));
    renames
}

/// Clicks this name in a window for files as from the hardware, so often, each click by itself.
pub(crate) fn click(run: i32, name: &str, times: usize, right: bool) {
    let Some(el) = find(run, "AXFilename", name, &["AXWebArea"]) else {
        return println!("       no name to click");
    };
    press(&el, times, right);
}

fn press(el: &AXUIElement, times: usize, right: bool) {
    let pair = |what, kind| {
        let mut to = [0f64; 2];
        let value = get(el, what)?.downcast::<AXValue>().ok()?;
        // SAFETY: a point and a size are two numbers each, and the kind is checked by the call.
        unsafe { value.value(kind, NonNull::from(&mut to).cast()) }.then_some(to)
    };
    let (Some(at), Some(size)) =
        (pair("AXPosition", AXValueType::CGPoint), pair("AXSize", AXValueType::CGSize))
    else {
        return println!("       the name doesn't say where it is");
    };
    // On its first letters.
    let to = CGPoint::new(at[0] + 12.0, at[1] + size[1] / 2.0);
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let (button, down, up) = if right {
        (CGMouseButton::Right, CGEventType::RightMouseDown, CGEventType::RightMouseUp)
    } else {
        (CGMouseButton::Left, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp)
    };
    for _ in 0..times {
        for kind in [CGEventType::MouseMoved, down, up] {
            let event = CGEvent::new_mouse_event(source.as_deref(), kind, to, button);
            CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
            std::thread::park_timeout(Duration::from_millis(60));
        }
        std::thread::park_timeout(Duration::from_millis(1500));
    }
}

/// Brings the window with the page over the others of its app, and clicks into the page. Whether that has the cursor then.
pub(crate) fn raise(run: i32) -> bool {
    let up = |el: &AXUIElement, what| get(el, what).and_then(|v| v.downcast::<AXUIElement>().ok());
    let words = find(run, "AXValue", "Photos for the shop", &[]).unwrap();
    let window = up(&words, "AXWindow").unwrap();
    // SAFETY: it takes a name and gives a number.
    let done = unsafe { window.perform_action(&CFString::from_str("AXRaise")) };
    std::thread::park_timeout(Duration::from_millis(500));
    press(&words, 1, false);
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let has = up(&app, "AXFocusedWindow") == Some(window);
    println!("       the window with the page is raised: {done:?}, and has the keyboard: {has}");
    has
}

/// Puts the cursor into this name in a window for files.
pub(crate) fn cursor_in(run: i32, name: &str) -> bool {
    cursor_on(run, "AXFilename", name)
}

/// Puts the cursor on the first one whose `what` is that, and reads back whether it has it.
pub(crate) fn cursor_on(run: i32, what: &str, that: &str) -> bool {
    find(run, what, that, &["AXWebArea"]).is_some_and(|el| cursor_to(&el, that))
}

/// Puts the cursor into the list that this file is in.
pub(crate) fn cursor_by(run: i32, name: &str) -> bool {
    let mut at = find(run, "AXFilename", name, &["AXWebArea"]);
    while let Some(el) = at {
        let role = get(&el, "AXRole").and_then(|v| v.downcast::<CFString>().ok()).map(|v| v.to_string());
        if role.is_some_and(|r| ["AXOutline", "AXTable", "AXList", "AXBrowser"].contains(&&*r)) {
            return cursor_to(&el, "the list");
        }
        at = get(&el, "AXParent").and_then(|v| v.downcast::<AXUIElement>().ok());
    }
    false
}

fn cursor_to(el: &AXUIElement, that: &str) -> bool {
    // SAFETY: the cursor is a yes or a no.
    let done = unsafe { el.set_attribute_value(&CFString::from_str("AXFocused"), CFBoolean::new(true)) };
    std::thread::park_timeout(Duration::from_millis(500));
    let has = get(el, "AXFocused").and_then(|v| v.downcast::<CFBoolean>().ok()).is_some_and(|v| v.as_bool());
    println!("       the cursor is put on {that}: {done:?}, and it says that it has it: {has}");
    has
}

pub(crate) fn hosted() -> bool {
    std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted")
}

/// Whether a list of files has the cursor.
pub(crate) fn on_a_list(run: i32) -> bool {
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let at = get(&app, "AXFocusedUIElement").and_then(|v| v.downcast::<AXUIElement>().ok());
    let role = at.and_then(|el| get(&el, "AXRole")?.downcast::<CFString>().ok()).map(|v| v.to_string());
    println!("       the cursor is on {role:?}");
    role.is_some_and(|role| ["AXOutline", "AXTable", "AXList", "AXBrowser"].contains(&&*role))
}

/// A key of the person's, as from the hardware.
pub(crate) fn key(code: u16, held: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(key.as_deref(), held);
        CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
    }
}

/// A key as our hands send one, but without looking where it goes.
pub(crate) fn to_app(run: i32, code: u16) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::post_to_pid(run, key.as_deref());
    }
}

fn get(el: &AXUIElement, what: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the name outlives the call, and the place is ours.
    let said = unsafe { el.copy_attribute_value(&CFString::from_str(what), NonNull::from(&mut out)) };
    // SAFETY: we own what a call named "copy" gives.
    let value = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) });
    value.filter(|_| said == AXError::Success)
}

fn inside(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    let Some(all) = get(el, "AXChildren").and_then(|all| all.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    // SAFETY: what is inside an element are elements.
    let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().collect()
}

/// The first one in this app whose `what` is that, not looked for in these roles.
fn find(run: i32, what: &str, that: &str, skip: &[&str]) -> Option<CFRetained<AXUIElement>> {
    let text = |el: &AXUIElement, what| Some(get(el, what)?.downcast::<CFString>().ok()?.to_string());
    // SAFETY: any number will do.
    let mut left = vec![(unsafe { AXUIElement::new_application(run) }, 0)];
    while let Some((el, depth)) = left.pop() {
        if text(&el, what).is_some_and(|said| said == that) {
            return Some(el);
        }
        if depth >= 20 || !skip.is_empty() && text(&el, "AXRole").is_some_and(|r| skip.contains(&&*r)) {
            continue;
        }
        left.extend(inside(&el).into_iter().map(|el| (el, depth + 1)));
    }
    None
}
