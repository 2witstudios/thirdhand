//! A page in a real browser, what it was told, and the hands of a person who uses it: for the tests of what they typed there. Only on a hosted Mac.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::ptr::NonNull;
use std::sync::Mutex;
use std::time::Duration;

use engine::Call;
use engine::guard::{Ask, Question, Said};
use mac_hands::{clock, quirks};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGPoint, CGSize};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};

use super::placed::{self, ask};
use super::{form, who};

/// Letters, by where they are on the keyboard.
pub(crate) const F: u16 = 3;
pub(crate) const L: u16 = 37;
pub(crate) const M: u16 = 46;
pub(crate) const Q: u16 = 12;
pub(crate) const W: u16 = 13;

pub(crate) static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(crate) fn told() -> Vec<String> {
    TOLD.lock().unwrap().clone()
}

pub(crate) fn answer(mut to: TcpStream, page: &str) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    if let Some(what) = asked.split("/told?").nth(1).and_then(|a| a.split('&').next()) {
        TOLD.lock().unwrap().push(what.replace("%20", " "));
    }
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{page}", page.len());
}

pub(crate) fn serve(page: &'static str) -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to, page))));
    });
    port
}

pub(crate) struct Nobody;

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::No
    }
}

pub(crate) fn call() -> Call<'static> {
    Call { caller: who::agent(1), person: &Nobody, cancelled: &|| false }
}

pub(crate) fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// The person's key, as from the hardware.
pub(crate) fn key(code: u16, flags: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(15);
    }
}

pub(crate) fn click(at: CGPoint) {
    for sort in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(None, sort, at, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(30);
    }
}

/// macOS lets a request pass now and then, so it is made again.
pub(crate) fn bring(pid: u32) {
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
pub(crate) fn text(el: &AXUIElement) -> String {
    let value = placed::ask(el, "AXValue");
    value.and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string())).unwrap_or("not told".into())
}

pub(crate) fn has_cursor(pid: u32) -> Option<CFRetained<AXUIElement>> {
    // SAFETY: a number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    placed::ask(&app, "AXFocusedUIElement")?.downcast::<AXUIElement>().ok()
}

pub(crate) fn ends(name: &str) {
    let _ = Command::new("pkill").args(["-x", name]).status();
    form::wait("the browser to have ended", || {
        (!Command::new("pgrep").args(["-x", name]).output().unwrap().status.success()).then_some(())
    });
    pause(1500);
}

/// Opens the page. Started without a word Chrome puts a tab of its own over it, "What's New" (macOS 26, run 52287774243).
pub(crate) fn shows(name: &str, page: &str) {
    let mut open = Command::new("open");
    open.args(["-a", name]);
    if name != "Safari" {
        let home = std::env::temp_dir().join("thirdhand-bar");
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", home.display()));
    }
    assert!(open.arg(page).status().unwrap().success());
}

/// All that is in it, by what it says, up to 40 deep.
fn within(
    el: &AXUIElement,
    deep: usize,
    is: &dyn Fn(&AXUIElement) -> bool,
) -> Option<CFRetained<AXUIElement>> {
    let inside = ask(el, "AXChildren")?.downcast::<CFArray>().ok()?;
    // SAFETY: Accessibility gives arrays of CF objects only, and each is looked at before it is used.
    let inside = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(inside) };
    let inside = inside.iter().filter_map(|el| el.downcast::<AXUIElement>().ok()).collect::<Vec<_>>();
    let found = inside.iter().find(|el| is(el)).cloned();
    found.or_else(|| inside.iter().filter(|_| deep < 40).find_map(|el| within(el, deep + 1, is)))
}

/// What goes by this name in the window that this process has in use.
pub(crate) fn labelled(pid: u32, label: &str) -> CFRetained<AXUIElement> {
    let says = |el: &AXUIElement, name| {
        ask(el, name).is_some_and(|v| v.downcast_ref::<CFString>().is_some_and(|v| v.to_string() == label))
    };
    form::wait(label, || {
        // SAFETY: a number.
        let app = unsafe { AXUIElement::new_application(pid as i32) };
        let window = ask(&app, "AXFocusedWindow")?.downcast::<AXUIElement>().ok()?;
        within(&window, 0, &|el| says(el, "AXDescription") || says(el, "AXTitle"))
    })
}

/// Its middle, on the screen.
pub(crate) fn middle(el: &AXUIElement) -> CGPoint {
    let (mut at, mut size) = (CGPoint::ZERO, CGSize::ZERO);
    let value = |name| ask(el, name).and_then(|v| v.downcast::<AXValue>().ok()).unwrap();
    // SAFETY: each says no if it is of another sort, and the places are ours.
    unsafe {
        assert!(value("AXPosition").value(AXValueType::CGPoint, NonNull::from(&mut at).cast()));
        assert!(value("AXSize").value(AXValueType::CGSize, NonNull::from(&mut size).cast()));
    }
    CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}
