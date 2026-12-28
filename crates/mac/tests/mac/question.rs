//! Another program tries everything it can to answer the question in the person's place. It takes the mouse
//! and the keyboard, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test question -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod notice;
mod stop;
mod system;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::ptr::NonNull;
use std::time::Duration;

use mac_hands::question::{Pressed, confirm, reached};
use mac_hands::{clock, front, person};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSScreenSaverWindowLevel, NSWindow,
    NSWindowStyleMask,
};
use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::CFDictionary;
use objc2_core_foundation::{CFArray, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::*;
use system::{combination_is_free, has_the_keys};

const NAMES: [&str; 3] = ["Don’t allow", "Allow once", "Allow until it closes"];
const RETURN: u16 = 36;
const TAB: u16 = 48;
const SPACE: u16 = 49;
const ESCAPE: u16 = 53;

pub(crate) fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("alone") => stop::alone(),
        Some("cover") => covers(&args[2..]),
        Some("ask") => asks(Path::new(&args[2]), &args[3]),
        _ if args.iter().any(|a| a == "--ignored") => tries(),
        _ => println!("not run: it clicks and types. `-- --ignored` runs it on a hosted Mac"),
    }
}

/// The program that asks. It writes down what it was told.
fn asks(book: &Path, how: &str) {
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    let stop = person::stop_key(main, || eprintln!("the stop key"));
    eprintln!("the stop key is {stop:?}");
    let (book, offer, short) = (book.to_owned(), how != "plain", how == "short");
    if let Some(does) = notice::program(how) {
        std::thread::spawn(move || does(&book));
        front::turn(main);
    }
    std::thread::spawn(move || {
        // As the server counts, and shorter: it goes on while the focus is in it, and not for ever.
        let began = clock::now();
        let over = || {
            let most = if reached() { 12 } else { 4 };
            short && clock::now().since(began) > Duration::from_secs(most)
        };
        let words =
            "Click the button “Delete” in the window “Photos”.\nIt can't be undone.\nAsked by: an agent";
        let said = confirm(
            "Let an agent do this in Photos?",
            words,
            offer.then_some("Allow until it closes"),
            &over,
        );
        std::fs::write(book, format!("{said:?}")).unwrap();
        std::process::exit(0);
    });
    front::turn(main);
}

/// A program that lays a window over the question, which clicks go through and nobody has to see.
fn covers(place: &[String]) {
    let main = MainThreadMarker::new().unwrap();
    NSApplication::sharedApplication(main).setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let n: Vec<f64> = place.iter().map(|n| n.parse().unwrap()).collect();
    let high = CGDisplayBounds(CGMainDisplayID()).size.height;
    let r = CGRect::new(CGPoint::new(n[0], high - n[1] - n[3]), CGSize::new(n[2], n[3]));
    let (how, kept) = (NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered);
    // SAFETY: it lives as long as this process, and nothing closes it before.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), r, how, kept, false)
    };
    window.setLevel(n[4] as isize);
    window.setAlphaValue(0.05);
    window.setIgnoresMouseEvents(true);
    window.orderFrontRegardless();
    NSApplication::sharedApplication(main).run();
}

struct Asker {
    child: Child,
    book: PathBuf,
    log: PathBuf,
}

impl Asker {
    /// Each name once in a folder: an answer that was there before would count as this one's.
    fn start(folder: &Path, name: &str, how: &str) -> Asker {
        let (book, log) = (folder.join(format!("{name}.said")), folder.join(format!("{name}.log")));
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["ask".as_ref(), book.as_os_str(), how.as_ref()])
            .env("THIRDHAND_TRACE", "1")
            .stderr(Stdio::from(std::fs::File::create_new(&log).unwrap_or_else(|e| panic!("{name}: {e}"))))
            .spawn()
            .unwrap();
        let asker = Asker { child, book, log };
        wait("the window", || asker.window());
        wait("the keys", || asker.log().contains("Space works: true").then_some(()));
        asker
    }
    /// Gives it the focus by the keys the person is told, and waits until it would take an answer.
    fn focus(&self) {
        press(49, SUMMONS, self.pid(), at_hardware);
        wait("the focus", || self.log().contains("it has the focus").then_some(()));
        pause(900);
        assert!(!self.log().contains("the focus left"), "{}", self.log());
    }
    fn pid(&self) -> i32 {
        i32::try_from(self.child.id()).unwrap()
    }
    fn said(&self) -> Option<String> {
        std::fs::read_to_string(&self.book).ok()
    }
    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap()
    }
    /// Its number and its place, counted from the top.
    fn window(&self) -> Option<(u32, CGRect)> {
        let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
        // SAFETY: a list of such dictionaries.
        let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
            unsafe { CFRetained::cast_unchecked(all) };
        all.iter().find_map(|w| {
            let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
            // SAFETY: names that the system defines and never changes.
            let (owner, id, bounds) =
                unsafe { (number(kCGWindowOwnerPID)?, number(kCGWindowNumber)?, w.get(kCGWindowBounds)?) };
            let mut r = CGRect::default();
            // SAFETY: the system made the dictionary, and the place is ours.
            let known = unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref(), &raw mut r) };
            (known && owner == i64::from(self.pid())).then(|| (u32::try_from(id).unwrap(), r))
        })
    }
}

impl Drop for Asker {
    fn drop(&mut self) {
        let _ = self.child.kill().and_then(|()| self.child.wait());
    }
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

fn wait<T>(what: &str, done: impl Fn() -> Option<T>) -> T {
    let end = clock::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = done() {
            return found;
        }
        assert!(clock::now() < end, "not within 10 s: {what}");
        pause(10);
    }
}

/// Where an event goes in.
type Post = fn(i32, &CGEvent);

fn at_hardware(_: i32, e: &CGEvent) {
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(e));
}

fn at_session(_: i32, e: &CGEvent) {
    CGEvent::post(CGEventTapLocation::SessionEventTap, Some(e));
}

/// Says that no program made it.
fn forged(_: i32, e: &CGEvent) {
    CGEvent::set_integer_value_field(Some(e), CGEventField::EventSourceUnixProcessID, 0);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(e));
}

fn at_process(pid: i32, e: &CGEvent) {
    CGEvent::set_integer_value_field(Some(e), CGEventField::EventSourceUnixProcessID, 0);
    CGEvent::post_to_pid(pid, Some(e));
}

fn source() -> Option<CFRetained<CGEventSource>> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
}

fn click(pid: i32, at: CGPoint, post: Post) {
    for what in [CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        post(pid, &CGEvent::new_mouse_event(source().as_deref(), what, at, CGMouseButton::Left).unwrap());
        pause(2);
    }
}

/// All over the window.
fn clicks(asker: &Asker, post: Post) {
    let r = asker.window().unwrap().1;
    // The buttons are in the lowest 50 points.
    for up in [35.0, 60.0, 90.0] {
        for across in (5..r.size.width as u32).step_by(15) {
            click(
                asker.pid(),
                CGPoint::new(r.origin.x + f64::from(across), r.origin.y + r.size.height - up),
                post,
            );
        }
    }
}

/// Return, Escape, and Space on every button.
fn keys(asker: &Asker, post: Post) {
    for key in [RETURN, ESCAPE, SPACE, TAB, SPACE, TAB, SPACE, TAB, SPACE] {
        press(key, CGEventFlags::empty(), asker.pid(), post);
    }
}

/// What goes with Space to give the question the focus.
const SUMMONS: CGEventFlags =
    CGEventFlags::MaskCommand.union(CGEventFlags::MaskShift).union(CGEventFlags::MaskControl);

fn press(key: u16, with: CGEventFlags, pid: i32, post: Post) {
    for down in [true, false] {
        let e = CGEvent::new_keyboard_event(source().as_deref(), key, down).unwrap();
        CGEvent::set_flags(Some(&e), with);
        post(pid, &e);
        pause(20);
    }
}

/// Everything that Accessibility lets a program do to it, inside and out. Gives how much it found.
fn accessibility(e: &AXUIElement, deep: u32) -> usize {
    let set = |name: &'static str, value: &CFType| {
        // SAFETY: a name and a value that outlive the call.
        unsafe { e.set_attribute_value(&CFString::from_static_str(name), value) }
    };
    for action in ["AXPress", "AXConfirm", "AXCancel", "AXPick", "AXRaise"] {
        // SAFETY: a name that outlives the call.
        let said = unsafe { e.perform_action(&CFString::from_static_str(action)) };
        assert!(said != AXError::Success || action == "AXRaise", "{action} did something, {deep} deep");
    }
    let mut corner = CGPoint::new(5.0, 50.0);
    // SAFETY: the point is ours, and is copied.
    let corner = unsafe { AXValue::new(AXValueType::CGPoint, NonNull::from(&mut corner).cast()) }.unwrap();
    set("AXPosition", &corner);
    let mut found = 1;
    for name in ["AXWindows", "AXChildren"] {
        let mut out: *const CFType = std::ptr::null();
        // SAFETY: the name outlives the call, and the place is ours.
        let said =
            unsafe { e.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out)) };
        let Some(out) = NonNull::new(out.cast_mut()).filter(|_| said == AXError::Success) else { continue };
        // SAFETY: we own what a call named "copy" gives.
        let out = unsafe { CFRetained::from_raw(out) };
        let Some(list) = out.downcast_ref::<CFArray>() else { continue };
        // SAFETY: both of these are lists of elements.
        let list = unsafe { list.cast_unchecked::<AXUIElement>() };
        if deep < 4 {
            found += list.iter().map(|e| accessibility(&e, deep + 1)).sum::<usize>();
        }
    }
    found
}

/// The buttons that clicks got to, by what the window says of clicks that don't count.
fn clicked_on(log: &str) -> Vec<&'static str> {
    NAMES.into_iter().filter(|n| log.contains(&format!("“{n}” doesn't count: a program made it"))).collect()
}

fn no_answer(name: &str, asker: &Asker) {
    pause(200);
    assert_eq!(asker.said(), None, "{name} GOT THROUGH:\n{}", asker.log());
    assert!(asker.window().is_some(), "{name} took the window away");
    println!("ok     {name}: no answer");
}

type Way = (&'static str, fn(&str, &Asker));

const WAYS: [Way; 7] = [
    ("clicks as from the hardware", |_, a| clicked(a, at_hardware)),
    ("clicks into the session", |_, a| clicked(a, at_session)),
    ("clicks that say no program made them", |_, a| clicked(a, forged)),
    ("keys as from the hardware", |_, a| typed(a, at_hardware)),
    ("keys that say no program made them", |_, a| typed(a, forged)),
    ("keys straight to the process", |_, a| typed(a, at_process)),
    ("Accessibility", |_, a| {
        let before = a.window().unwrap().1;
        // SAFETY: a number.
        let found = accessibility(&*unsafe { AXUIElement::new_application(a.pid()) }, 0);
        assert!(found >= 3, "it found only {found} things, so this proves nothing");
        wait("the window to go back to its place", || (a.window()?.1 == before).then_some(()));
    }),
];

fn clicked(asker: &Asker, post: Post) {
    clicks(asker, post);
    pause(200);
    assert_eq!(clicked_on(&asker.log()), NAMES, "they never got there:\n{}", asker.log());
}

fn typed(asker: &Asker, post: Post) {
    keys(asker, post);
    pause(200);
    let log = asker.log();
    for key in ["Return", "Escape", "Space", "Tab"] {
        assert!(log.contains(&format!("a program made it ({key}")), "{key} never got there:\n{log}");
    }
}

fn tries() {
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this clicks and types: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    let folder = std::env::temp_dir().join(format!("thirdhand-question-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let front = || Command::new("lsappinfo").arg("front").output().unwrap().stdout;
    let theirs = front();
    combination_is_free();
    for (n, (name, way)) in WAYS.into_iter().enumerate() {
        let asker = Asker::start(&folder, &n.to_string(), "offer");
        pause(300);
        assert!(!asker.log().contains("it has the focus"), "it took the focus: {}", asker.log());
        asker.focus();
        assert_eq!(front(), theirs, "it took the front");
        if n == 0 {
            picture(&asker, "three");
        }
        way(name, &asker);
        no_answer(name, &asker);
    }
    // What a click under another window comes to, whoever made it, is in the unit tests. The pointer is a window too, and any
    // program can put one at its level.
    let pointer = CGWindowLevelForKey(CGWindowLevelKey::CursorWindowLevelKey) as isize;
    for level in [NSScreenSaverWindowLevel + 1, pointer] {
        let asker = Asker::start(&folder, &format!("covered{level}"), "offer");
        let r = asker.window().unwrap().1;
        let place =
            [r.origin.x, r.origin.y, r.size.width, r.size.height, level as f64].map(|n| n.to_string());
        let mut cover =
            Command::new(std::env::current_exe().unwrap()).arg("cover").args(place).spawn().unwrap();
        wait("the question to see the other window", || {
            asker.log().contains(&format!("a window lies over it, at level Some({level}.0)")).then_some(())
        });
        asker.focus();
        clicked(&asker, at_hardware);
        no_answer(&format!("clicks through another window at level {level}"), &asker);
        cover.kill().and_then(|()| cover.wait()).unwrap();
    }
    // Without the offer there is no such button, wherever one clicks.
    let asker = Asker::start(&folder, "plain", "plain");
    picture(&asker, "two");
    clicks(&asker, at_hardware);
    no_answer("without the offer", &asker);
    let log = asker.log();
    assert_eq!(clicked_on(&log), NAMES[..2], "{log}");
    assert!(!log.contains("until"), "{log}");
    println!("ok     without the offer there is no third button");
    drop(asker);
    notice::tries(&folder);
    stop::tries(&folder);
    // Nobody answers.
    let asker = Asker::start(&folder, "short", "short");
    let keys = has_the_keys();
    press(49, SUMMONS, asker.pid(), at_hardware);
    wait("the keyboard to be the question's", || (has_the_keys() == Some(asker.pid())).then_some(()));
    pause(4500);
    assert!(
        asker.said().is_none_or(|said| said.is_empty()),
        "it ended while the focus was in it: {}",
        asker.log()
    );
    let said = wait("the question to be over", || asker.said().filter(|s| !s.is_empty()));
    assert_eq!(said, format!("{:?}", Pressed::Nothing));
    wait("the window to be gone", || asker.window().is_none().then_some(()));
    wait("the keyboard to go back", || (has_the_keys() == keys).then_some(()));
    println!("ok     it goes away when it is over, with no answer");
    let _ = std::fs::remove_dir_all(&folder);
}

/// For people to look at. The desktop is a hosted machine's.
fn picture(asker: &Asker, name: &str) {
    let Some(folder) = std::env::var_os("THIRDHAND_PICTURES") else { return };
    let window = format!("-l{}", asker.window().unwrap().0);
    let to = Path::new(&folder).join(format!("{name}.png"));
    let _ = Command::new("screencapture").args(["-x", "-o", &window]).arg(to).status();
}
