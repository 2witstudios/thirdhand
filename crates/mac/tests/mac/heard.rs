//! For a trial only: what a process with nothing but Accessibility is told of the person's clicks by AppKit's monitor for the mouse
//! button going down, and when, against when the app comes that the click called. Each line begins with HEARD.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect, CGSize};
use objc2_core_graphics::{
    CGEventField, CGPreflightListenEventAccess, CGPreflightPostEventAccess, CGPreflightScreenCaptureAccess,
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowBounds,
    kCGWindowNumber, kCGWindowOwnerName,
};
use objc2_foundation::NSOperationQueue;

use super::*;

/// One that was told: when, where, and the window by each of the three that can name it.
#[derive(Clone, Debug)]
struct Heard {
    at: engine::hands::Moment,
    place: CGPoint,
    windows: [i64; 3],
}

static HEARD: Mutex<Vec<Heard>> = Mutex::new(Vec::new());

/// The monitor, which only the main thread touches.
struct Kept(Option<Retained<AnyObject>>);
// SAFETY: it is made and let go of on the main thread, and only carried in between.
unsafe impl Send for Kept {}
static MONITOR: Mutex<Kept> = Mutex::new(Kept(None));

fn on_main(does: impl Fn() + Send + 'static) {
    let (tell, told) = std::sync::mpsc::channel();
    let block = RcBlock::new(move || {
        does();
        let _ = tell.send(());
    });
    // SAFETY: the block can be sent, since all it holds can.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
    told.recv_timeout(Duration::from_secs(5)).unwrap();
}

fn listen() {
    on_main(|| {
        let hears = RcBlock::new(|event: NonNull<NSEvent>| {
            let at = clock::now();
            // SAFETY: AppKit gives an event for as long as this runs.
            let event = unsafe { event.as_ref() };
            let own = event.CGEvent();
            let field = |f| CGEvent::integer_value_field(own.as_deref(), f);
            let heard = Heard {
                at,
                place: CGEvent::location(own.as_deref()),
                windows: [
                    event.windowNumber() as i64,
                    field(CGEventField::MouseEventWindowUnderMousePointer),
                    field(CGEventField::MouseEventWindowUnderMousePointerThatCanHandleThisEvent),
                ],
            };
            HEARD.lock().unwrap().push(heard);
        });
        let monitor =
            NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &hears);
        println!("HEARD macOS gave a monitor: {}", monitor.is_some());
        MONITOR.lock().unwrap().0 = monitor;
    });
}

fn stop() {
    on_main(|| {
        if let Some(monitor) = MONITOR.lock().unwrap().0.take() {
            // SAFETY: it is one that AppKit gave.
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
    });
}

/// All windows on the screen from the front to the back: number, whose, and where.
fn windows() -> Vec<(i64, String, CGRect)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (number, owner, bounds) = unsafe { (kCGWindowNumber, kCGWindowOwnerName, kCGWindowBounds) };
    let one = |w: CFRetained<CFDictionary<CFString, CFType>>| {
        let mut at = CGRect::default();
        let held = w.get(bounds)?;
        // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
        unsafe { CGRectMakeWithDictionaryRepresentation(held.downcast_ref(), &raw mut at) };
        let whose = w.get(owner)?.downcast_ref::<CFString>()?.to_string();
        Some((w.get(number)?.downcast_ref::<CFNumber>()?.as_i64()?, whose, at))
    };
    all.iter().filter_map(one).collect()
}

/// The first few windows that hold this point.
fn there(at: CGPoint) -> Vec<(i64, String)> {
    let holds = |r: &CGRect| {
        let (x, y) = (at.x - r.origin.x, at.y - r.origin.y);
        x >= 0.0 && y >= 0.0 && x < r.size.width && y < r.size.height
    };
    windows().into_iter().filter(|w| holds(&w.2)).map(|(n, whose, _)| (n, whose)).take(3).collect()
}

/// The middle of this thing, as its app says.
fn middle(el: &AXUIElement) -> Option<CGPoint> {
    let (mut at, mut size) = (CGPoint::default(), CGSize::default());
    let (place, wide) = (placed::ask(el, "AXPosition")?, placed::ask(el, "AXSize")?);
    // SAFETY: each is asked for as what it is, and written to a place of ours.
    unsafe {
        place.downcast_ref::<AXValue>()?.value(AXValueType::CGPoint, NonNull::from(&mut at).cast());
        wide.downcast_ref::<AXValue>()?.value(AXValueType::CGSize, NonNull::from(&mut size).cast());
    }
    Some(CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0))
}

/// The first thing of this title anywhere in it.
fn titled(el: &AXUIElement, title: &str, deep: usize) -> Option<CFRetained<AXUIElement>> {
    let all = dialogs::children(el)?;
    let named = |el: &AXUIElement| placed::ask(el, "AXTitle").is_some_and(|t| dialogs::text(&t) == title);
    let found = all.iter().find(|el| named(el)).cloned();
    found.or_else(|| if deep == 0 { None } else { all.iter().find_map(|el| titled(el, title, deep - 1)) })
}

/// Moves there and presses, and says when the button went down.
fn press(at: CGPoint) -> engine::hands::Moment {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let mut down = clock::now();
    for kind in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(source.as_deref(), kind, at, CGMouseButton::Left);
        if kind == CGEventType::LeftMouseDown {
            down = clock::now();
        }
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(20);
    }
    down
}

fn asks() -> Vec<String> {
    let known = ["UserNotificationCenter", "universalAccessAuthWarn", "SecurityAgent", "CoreServicesUIAgent"];
    windows().into_iter().map(|w| w.1).filter(|w| known.contains(&w.as_str())).collect()
}

pub(crate) fn clicks() -> usize {
    println!(
        "HEARD allowed: to listen {}, to post {}, to see the screen {}",
        CGPreflightListenEventAccess(),
        CGPreflightPostEventAccess(),
        CGPreflightScreenCaptureAccess()
    );
    let folder = std::env::temp_dir().join(format!("thirdhand-heard-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build_one(&folder, "heard/main.swift", &["Linker"]);
    let book = folder.join("book.txt");
    let app = folder.join("Linker.app");
    // Its app runs already, as one that a link brings forward does.
    assert!(Command::new("open").args(["-a", "Calculator"]).status().unwrap().success());
    pause(3000);
    assert!(Command::new("open").arg(app).arg("--args").arg(&book).status().unwrap().success());
    let pid = folder.join("book.txt.pid");
    let run: u32 = form::wait("the linker", || std::fs::read_to_string(&pid).ok()?.parse().ok());
    let mac = Mac::default();
    let find = |name: &str| engine::hands::Hands::find(&mac, name).unwrap().run as i32;
    let dock = Command::new("pgrep").args(["-x", "Dock"]).output().unwrap();
    let dock: i32 = String::from_utf8_lossy(&dock.stdout).trim().parse().unwrap();
    // SAFETY: numbers.
    let (dock, linker) =
        unsafe { (AXUIElement::new_application(dock), AXUIElement::new_application(run as i32)) };
    listen();
    pause(1500);
    println!("HEARD questions of macOS on the screen: {:?}", asks());
    let told = || std::fs::read_to_string(&book).unwrap_or_default().lines().count();
    for (what, comes) in [("link", Some("Calculator")), ("Dock", Some("com.apple.finder")), ("Save", None)] {
        let (mut late, mut before, mut missed) = (Vec::new(), Vec::new(), 0);
        for n in 0..20 {
            assert!(mac_hands::quirks::bring_without_windows(run.into()));
            form::wait("the linker in front", || (form::front() == Some(run)).then_some(()));
            pause(800);
            let el = match what {
                "link" => titled(&linker, "Link", 3),
                "Dock" => titled(&dock, "Finder", 3),
                _ => titled(&linker, "File", 3),
            };
            let at = el.as_deref().and_then(middle).unwrap_or_else(|| panic!("nowhere to click: {what}"));
            HEARD.lock().unwrap().clear();
            let (had, under) = (told(), there(at));
            let mut downs = vec![press(at)];
            if what == "Save" {
                pause(400);
                let save = titled(&linker, "File", 3).and_then(|file| titled(&file, "Save", 2));
                let at = save.as_deref().and_then(middle).expect("the item in the menu");
                downs.push(press(at));
            }
            let from = downs[0];
            let mut came = None;
            while clock::now().since(from) < Duration::from_millis(1500) {
                let now = front::now();
                if let Some(app) = comes
                    && came.is_none()
                    && now.app == Some(find(app) as u64)
                {
                    came = Some(now.since);
                }
                pause(2);
            }
            let heard = HEARD.lock().unwrap().clone();
            missed += downs.len().abs_diff(heard.len());
            let ms = |later: engine::hands::Moment, than: engine::hands::Moment| {
                if later >= than {
                    later.since(than).as_secs_f64() * 1000.0
                } else {
                    -(than.since(later).as_secs_f64() * 1000.0)
                }
            };
            let after: Vec<_> = heard.iter().zip(&downs).map(|(h, d)| ms(h.at, *d)).collect();
            late.extend(after.iter().copied());
            let ahead = heard.first().zip(came).map(|(h, came)| ms(came, h.at));
            before.extend(ahead);
            println!(
                "HEARD {what} {n}: {} of {} told, {after:.1?} ms after the button, {ahead:.1?} ms before the app came, \
                 at {:?} for {at:?}, windows {:?}, looked up {under:?}, the app was told {}",
                heard.len(),
                downs.len(),
                heard.iter().map(|h| (h.place.x, h.place.y)).collect::<Vec<_>>(),
                heard.iter().map(|h| h.windows).collect::<Vec<_>>(),
                told() - had
            );
        }
        late.sort_by(f64::total_cmp);
        before.sort_by(f64::total_cmp);
        println!(
            "HEARD {what}: {missed} not told or too many; told after {late:.1?} ms; before the app came by {before:.1?} ms"
        );
    }
    println!("HEARD questions of macOS on the screen: {:?}", asks());
    stop();
    HEARD.lock().unwrap().clear();
    press(CGPoint::new(550.0, 500.0));
    pause(1000);
    println!("HEARD after it was taken off: {}", HEARD.lock().unwrap().len());
    for app in ["Linker", "Calculator"] {
        let _ = Command::new("pkill").args(["-x", app]).status();
    }
    let _ = std::fs::remove_dir_all(&folder);
    0
}
