//! What macOS says of a window for files, asked past our hands, and what a person does there.

use std::collections::BTreeSet;
use std::process::Command;
use std::ptr::NonNull;
use std::time::Duration;

use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint,
};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowOwnerPID,
};

pub(crate) fn hosted() -> bool {
    std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted")
}

/// Whether a list of files has the cursor.
pub(crate) fn on_a_list(run: i32) -> bool {
    let role =
        cursor(run).and_then(|el| get(&el, "AXRole")?.downcast::<CFString>().ok()).map(|v| v.to_string());
    println!("       the cursor is on {role:?}");
    role.is_some_and(|role| ["AXOutline", "AXTable", "AXList", "AXBrowser"].contains(&&*role))
}

/// Prints what has the cursor in this app and what that is in, and tells whether that is a file's name: a field or an editor
/// that says so or is in a row.
pub(crate) fn writes(run: i32, when: &str) -> bool {
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let up = |el: &AXUIElement, what: &str| get(el, what).and_then(|v| v.downcast::<AXUIElement>().ok());
    let text =
        |el: &AXUIElement, what: &str| get(el, what)?.downcast::<CFString>().ok().map(|v| v.to_string());
    let (mut at, mut all, mut roles) = (up(&app, "AXFocusedUIElement"), Vec::new(), Vec::new());
    if at.is_none() {
        println!("       {when}, no cursor is told: {:?}", fails(&app, "AXFocusedUIElement"));
    }
    let mut file = false;
    while let Some(el) = at.filter(|_| all.len() < 12) {
        let told = ["AXRole", "AXIdentifier", "AXFilename", "AXValue", "AXSubrole", "AXRoleDescription"]
            .map(|what| text(&el, what).unwrap_or("-".into()));
        file |= told[2] != "-" || told[0] == "AXRow" || told[1] == "ShrinkToFit Text Field";
        roles.push(told[0].clone());
        let unclear =
            ["AXRole", "AXSubrole", "AXIdentifier", "AXParent"].map(|what| (what, fails(&el, what)));
        let unclear: Vec<_> = unclear.into_iter().filter_map(|(what, why)| Some((what, why?))).collect();
        all.push(
            told.join(" ")
                + &if unclear.is_empty() { String::new() } else { format!(" UNCLEAR {unclear:?}") },
        );
        at = up(&el, "AXParent");
    }
    let writes = roles.first().is_some_and(|role| role.starts_with("AXText"));
    println!("       {when}, the cursor is in a name: {}: {}", writes && file, all.join(" < "));
    writes && file
}

/// Chooses "Rename" in the menu of this name, and tells whether it has one there.
pub(crate) fn rename(run: i32, name: &str) -> bool {
    click(run, name, false);
    click(run, name, true);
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

/// Clicks this name in a window for files as from the hardware, once.
pub(crate) fn click(run: i32, name: &str, right: bool) {
    let Some(el) = find(run, "AXFilename", name, &["AXWebArea"]) else {
        return println!("       no name to click");
    };
    press(&el, right);
}

fn press(el: &AXUIElement, right: bool) {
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
    for kind in [CGEventType::MouseMoved, down, up] {
        let event = CGEvent::new_mouse_event(source.as_deref(), kind, to, button);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::park_timeout(Duration::from_millis(60));
    }
    // Two within a moment would be a double click.
    std::thread::park_timeout(Duration::from_millis(1200));
}

/// Brings the window with the page over the others of its app, and clicks into the page. Whether that has the cursor then.
pub(crate) fn raise(run: i32) -> bool {
    raise_with(run, "Photos for the shop").expect("the page isn't there")
}

/// The same for the window whose page has these words, if one has.
pub(crate) fn raise_with(run: i32, words: &str) -> Option<bool> {
    let up = |el: &AXUIElement, what| get(el, what).and_then(|v| v.downcast::<AXUIElement>().ok());
    let words = find(run, "AXValue", words, &[])?;
    let window = up(&words, "AXWindow").unwrap();
    // SAFETY: it takes a name and gives a number.
    let done = unsafe { window.perform_action(&CFString::from_str("AXRaise")) };
    std::thread::park_timeout(Duration::from_millis(500));
    press(&words, false);
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let has = up(&app, "AXFocusedWindow") == Some(window);
    println!("       the window with the page is raised: {done:?}, and has the keyboard: {has}");
    Some(has)
}

/// The app in front, as macOS calls it.
pub(crate) fn in_front() -> String {
    let said = |args: &[&str]| {
        let said = Command::new("lsappinfo").args(args).output();
        said.map_or(String::new(), |said| String::from_utf8_lossy(&said.stdout).trim().to_owned())
    };
    said(&["info", "-only", "name", &said(&["front"])])
}

/// What stands in the field that "Rename" brings up, whoever has the cursor, and each window of this app: what it says that it is, and
/// whether that field is right in it. Printed too, since from behind an app needn't tell its cursor.
pub(crate) fn renaming(run: i32) -> (Option<String>, Vec<(String, bool)>) {
    const RENAMES: &str = "ShrinkToFit Text Field";
    let text = |el: &AXUIElement, what| Some(get(el, what)?.downcast::<CFString>().ok()?.to_string());
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    println!("       a cursor: {}, {:?}", cursor(run).is_some(), fails(&app, "AXFocusedUIElement"));
    let mut windows = Vec::new();
    for window in elements(&app, "AXWindows") {
        let its = format!("{:?}", ["AXRole", "AXSubrole", "AXIdentifier"].map(|what| text(&window, what)));
        let on: Vec<_> =
            inside(&window).iter().map(|el| (text(el, "AXRole"), text(el, "AXIdentifier"))).collect();
        println!("       a window {its} with {on:?}");
        windows.push((its, on.iter().any(|(_, id)| id.as_deref() == Some(RENAMES))));
    }
    let field = find(run, "AXIdentifier", RENAMES, &["AXWebArea"]);
    (field.map(|field| text(&field, "AXValue").unwrap_or_default()), windows)
}

/// Whether this file is selected in a window for files: itself, what it is in, or as a child of its list.
pub(crate) fn selected(run: i32, name: &str) -> bool {
    let mut at = find(run, "AXFilename", name, &["AXWebArea"]);
    for _ in 0..4 {
        let Some(el) = at else { return false };
        let says = get(&el, "AXSelected").and_then(|v| v.downcast::<CFBoolean>().ok());
        let up = get(&el, "AXParent").and_then(|v| v.downcast::<AXUIElement>().ok());
        let of = up.as_ref().is_some_and(|up| elements(up, "AXSelectedChildren").contains(&el));
        if of || says.is_some_and(|v| v.as_bool()) {
            return true;
        }
        let role = get(&el, "AXRole").and_then(|v| v.downcast::<CFString>().ok()).map(|v| v.to_string());
        let many = ["AXSelectedChildren", "AXSelectedRows"]
            .map(|what| (elements(&el, what).len(), fails(&el, what)));
        println!(
            "       not selected by {role:?}: AXSelected {:?}, selected in it {many:?}",
            fails(&el, "AXSelected")
        );
        at = up;
    }
    false
}

pub(crate) fn in_columns(run: i32) -> bool {
    find(run, "AXRole", "AXBrowser", &["AXWebArea"]).is_some()
}

/// The next window for files shows them so: 1 is columns, 2 a list and 3 pictures.
pub(crate) fn shows(view: &str) {
    for name in ["NSNavPanelFileListModeForOpenMode2", "NSNavPanelFileLastListModeForOpenModeKey"] {
        let _ = Command::new("defaults").args(["write", "-g", name, "-int", view]).status();
    }
}

/// A key of the person's, as from the hardware.
pub(crate) fn key(code: u16, held: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let send = |code, down, flags| {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(key.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
    };
    // Shift and Command go down before it and up after it, as by a hand: else macOS takes them as held from then on, and the hands
    // wait for whoever holds one (run 52584617311, where the test after this one didn't begin).
    let with = [(56, CGEventFlags::MaskShift), (55, CGEventFlags::MaskCommand)];
    let with = with.into_iter().filter(|(_, flag)| held.contains(*flag));
    with.clone().for_each(|(key, _)| send(key, true, held));
    [true, false].into_iter().for_each(|down| send(code, down, held));
    with.for_each(|(key, _)| send(key, false, CGEventFlags::empty()));
}

/// A text that the person writes.
pub(crate) fn types(text: &str) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for letter in text.chars() {
        let units: Vec<u16> = letter.to_string().encode_utf16().collect();
        for down in [true, false] {
            let key = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
            CGEvent::set_flags(key.as_deref(), CGEventFlags::empty());
            // SAFETY: as many as there are, and they are copied.
            unsafe { CGEvent::keyboard_set_unicode_string(key.as_deref(), units.len() as _, units.as_ptr()) };
            CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
        }
        std::thread::park_timeout(Duration::from_millis(15));
    }
}

/// A key as our hands send one, with what it writes, but without looking where it goes.
pub(crate) fn to_app(run: i32, code: u16, writes: &str) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let units: Vec<u16> = writes.encode_utf16().collect();
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        // SAFETY: as many as there are, and they are copied.
        unsafe { CGEvent::keyboard_set_unicode_string(key.as_deref(), units.len() as _, units.as_ptr()) };
        CGEvent::post_to_pid(run, key.as_deref());
    }
}

fn cursor(run: i32) -> Option<CFRetained<AXUIElement>> {
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    get(&app, "AXFocusedUIElement")?.downcast().ok()
}

/// The text in what has the cursor.
pub(crate) fn written(run: i32) -> Option<String> {
    let el = cursor(run)?;
    Some(get(&el, "AXValue")?.downcast::<CFString>().ok()?.to_string())
}

/// Sets the text of what has the cursor, as our hands do, but without looking what it is.
pub(crate) fn gives(run: i32, text: &str) {
    let Some(el) = cursor(run) else { return println!("       nothing has the cursor") };
    // SAFETY: a field's value is a text.
    let done = unsafe { el.set_attribute_value(&CFString::from_str("AXValue"), &CFString::from_str(text)) };
    println!("       its text set: {done:?}");
}

pub(crate) fn a_menu_is_open(run: i32) -> bool {
    find(run, "AXRole", "AXMenu", &["AXWebArea", "AXMenuBar"]).is_some()
}

/// The programs that answer for the window for files and for what is in it, with where each is. Prints those that have a window on the
/// screen too.
pub(crate) fn programs(run: i32) -> Vec<(i32, String)> {
    let called = |pid: i32| {
        let said = Command::new("ps").args(["-o", "comm=", "-p", &pid.to_string()]).output();
        said.map_or_else(|_| "?".into(), |said| String::from_utf8_lossy(&said.stdout).trim().to_owned())
    };
    let of = |el: &AXUIElement| {
        let mut pid = 0;
        // SAFETY: `pid` is ours to write to.
        let said = unsafe { el.pid(NonNull::from(&mut pid)) };
        (said == AXError::Success).then_some(pid)
    };
    let mut answer = Vec::new();
    for name in ["open-panel", "save-panel"] {
        let Some(panel) = find(run, "AXIdentifier", name, &["AXWebArea"]) else { continue };
        let (mut left, mut pids) = (vec![panel], BTreeSet::new());
        while let Some(el) = left.pop() {
            pids.extend(of(&el));
            left.extend(inside(&el));
        }
        let its: Vec<_> = pids.into_iter().map(|pid| (pid, called(pid))).collect();
        println!("       {name} is answered for by {its:?}");
        answer.extend(its);
    }
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: a name that the system defines and never changes.
    let owner = unsafe { kCGWindowOwnerPID };
    let owners = all.iter().filter_map(|w| w.get(owner)?.downcast_ref::<CFNumber>()?.as_i32());
    let owners: BTreeSet<i32> = owners.collect();
    println!("       windows on the screen are of {:?}", owners.into_iter().map(called).collect::<Vec<_>>());
    answer
}

/// Prints what macOS says of the name of the field for a new file's name, and which windows both are in.
pub(crate) fn titles(run: i32) {
    let Some(field) = find(run, "AXIdentifier", "saveAsNameTextField", &["AXWebArea"]) else {
        return println!("       no field for a new file's name");
    };
    let up = |el: &AXUIElement, what| get(el, what).and_then(|v| v.downcast::<AXUIElement>().ok());
    let text = |el: &AXUIElement, what| Some(get(el, what)?.downcast::<CFString>().ok()?.to_string());
    let about = |el: &AXUIElement| {
        let window = up(el, "AXWindow").map(|w| (text(&w, "AXRole"), text(&w, "AXIdentifier")));
        let parent = up(el, "AXParent").and_then(|p| text(&p, "AXRole"));
        [text(el, "AXRole"), text(el, "AXValue"), Some(format!("{window:?}")), parent]
    };
    let title = up(&field, "AXTitleUIElement");
    let same = title.as_ref().map(|t| up(t, "AXWindow") == up(&field, "AXWindow"));
    println!(
        "       the field: {:?}; its name: {:?}; in one window: {same:?}",
        about(&field),
        title.as_deref().map(about)
    );
}

/// What stands in each field for a new file's name, in all windows of this app.
pub(crate) fn fields(run: i32) -> Vec<String> {
    let text = |el: &AXUIElement, what| Some(get(el, what)?.downcast::<CFString>().ok()?.to_string());
    // SAFETY: any number will do.
    let mut left = vec![(unsafe { AXUIElement::new_application(run) }, 0)];
    let mut found = Vec::new();
    while let Some((el, depth)) = left.pop() {
        if text(&el, "AXIdentifier").as_deref() == Some("saveAsNameTextField") {
            found.extend(text(&el, "AXValue"));
        } else if depth < 20 && text(&el, "AXRole").as_deref() != Some("AXWebArea") {
            left.extend(inside(&el).into_iter().map(|el| (el, depth + 1)));
        }
    }
    found
}

pub(crate) fn get(el: &AXUIElement, what: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the name outlives the call, and the place is ours.
    let said = unsafe { el.copy_attribute_value(&CFString::from_str(what), NonNull::from(&mut out)) };
    // SAFETY: we own what a call named "copy" gives.
    let value = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) });
    value.filter(|_| said == AXError::Success)
}

/// Why it can't say this. That it has no such thing is an answer.
fn fails(el: &AXUIElement, what: &str) -> Option<AXError> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: as in `get`, which lets go of what comes.
    let said = unsafe { el.copy_attribute_value(&CFString::from_str(what), NonNull::from(&mut out)) };
    // SAFETY: the same.
    drop(NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) }));
    (![AXError::Success, AXError::NoValue, AXError::AttributeUnsupported].contains(&said)).then_some(said)
}

fn inside(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    elements(el, "AXChildren")
}

pub(crate) fn elements(el: &AXUIElement, what: &str) -> Vec<CFRetained<AXUIElement>> {
    let Some(all) = get(el, what).and_then(|all| all.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    // SAFETY: what is inside an element are elements.
    let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().collect()
}

/// The first one in this app whose `what` is that, not looked for in these roles.
pub(crate) fn find(run: i32, what: &str, that: &str, skip: &[&str]) -> Option<CFRetained<AXUIElement>> {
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
