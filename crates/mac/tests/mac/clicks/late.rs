//! For a trial only: how long Chrome gives its guess for what lies at a place, before the page's own answer is there. Each line begins
//! with LATE. The covered button is what the guess names, and never what lies there.

use std::ptr::NonNull;

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGSize};

use super::*;

fn ask(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut got: *const CFType = std::ptr::null();
    // SAFETY: a name, and a place of ours to write to. What it gives is ours to let go of.
    unsafe {
        el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut got));
        NonNull::new(got.cast_mut()).map(|got| CFRetained::from_raw(got))
    }
}

fn find(el: &AXUIElement, name: &str, deep: usize) -> Option<CFRetained<AXUIElement>> {
    if deep == 0 {
        return None;
    }
    let inside = ask(el, "AXChildren")?;
    // SAFETY: it is a list of elements, as its documentation says.
    let inside = unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(inside) };
    inside.iter().find_map(|c| {
        let is = |what| {
            ask(&c, what).is_some_and(|t| t.downcast_ref::<CFString>().is_some_and(|t| t.to_string() == name))
        };
        let button = ask(&c, "AXRole")
            .is_some_and(|r| r.downcast_ref::<CFString>().is_some_and(|r| r.to_string() == "AXButton"));
        if button && (is("AXTitle") || is("AXDescription")) { Some(c) } else { find(&c, name, deep - 1) }
    })
}

fn lies_in(el: &AXUIElement) -> (CGPoint, CGSize) {
    let (mut at, mut size) = (CGPoint::default(), CGSize::default());
    let (place, large) = (ask(el, "AXPosition").unwrap(), ask(el, "AXSize").unwrap());
    // SAFETY: each is what its name says, and the places are ours to write to.
    unsafe {
        let is = place.downcast_ref::<AXValue>().unwrap();
        assert!(is.value(AXValueType::CGPoint, NonNull::from(&mut at).cast()));
        let is = large.downcast_ref::<AXValue>().unwrap();
        assert!(is.value(AXValueType::CGSize, NonNull::from(&mut size).cast()));
    }
    (at, size)
}

fn middle(el: &AXUIElement) -> CGPoint {
    let (at, size) = lies_in(el);
    CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// Beside it, nearer ones first: what the page has there may hold both, and then it answers for its middle too.
fn beside(el: &AXUIElement) -> Vec<CGPoint> {
    let (at, size) = lies_in(el);
    let (across, down) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
    [4.0, 14.0, 40.0, 120.0]
        .iter()
        .flat_map(|by| {
            let (left, right) = (at.x - by, at.x + size.width + by);
            let (top, bottom) = (at.y - by, at.y + size.height + by);
            [(across, bottom), (right, down), (left, down), (across, top), (right, bottom), (left, top)]
        })
        .map(|(x, y)| CGPoint::new(x, y))
        .collect()
}

/// Chrome keeps the last answer of the page with the place it holds for, and guesses anywhere else. So it is asked beside the control
/// until its middle is said to be something else. From then on the control is named there only if the page itself said so.
/// Twice, since an answer to an earlier question can come in between. Gives the verdict, after how long, and which place beside it.
fn sure(app: &AXUIElement, el: &AXUIElement, long: u64) -> (Option<bool>, f64, usize, usize) {
    let (from, at, places) = (clock::now(), middle(el), beside(el));
    let since = || clock::now().since(from).as_secs_f64() * 1000.0;
    let (mut n, mut other, mut turns, mut others, mut asked) = (0, false, 0, 0, 0);
    while since() < long as f64 {
        asked += 1;
        if is_in(lies(app, at), el) {
            if other {
                turns += 1;
                if turns == 2 {
                    return (Some(true), since(), n, asked);
                }
            } else if others == 0 && asked > 1 {
                // That place didn't help.
                n = (n + 1) % places.len();
            }
            (other, others) = (false, 0);
            let _ = lies(app, places[n]);
        } else {
            (other, others) = (true, others + 1);
        }
        pause(4);
    }
    // Something else to the end: it is covered, or the page hasn't answered since.
    (other.then_some(false), since(), n, asked)
}

fn lies(app: &AXUIElement, at: CGPoint) -> Option<CFRetained<AXUIElement>> {
    let mut out: *const AXUIElement = std::ptr::null();
    // SAFETY: a place of ours to write to, and what it gives is ours to let go of.
    unsafe {
        app.copy_element_at_position(at.x as f32, at.y as f32, NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn is_in(found: Option<CFRetained<AXUIElement>>, el: &AXUIElement) -> bool {
    let mut found = found;
    for _ in 0..6 {
        let Some(on) = found else { return false };
        if *on == *el {
            return true;
        }
        found = ask(&on, "AXParent").and_then(|up| up.downcast::<AXUIElement>().ok());
    }
    false
}

pub(in super::super) fn measured(mac: &Mac, app: &App) {
    // The browser is behind, as it is when an agent uses it.
    let end = clock::now() + Duration::from_secs(20);
    while front::now().app.is_none_or(|f| f == app.run) {
        assert!(clock::now() < end, "the browser stays in front");
        assert!(Command::new("open").args(["-a", "TextEdit"]).status().unwrap().success());
        pause(500);
    }
    // Its pages are told only once somebody reads them.
    read(mac, app);
    // SAFETY: a number.
    let browser = unsafe { AXUIElement::new_application(app.run as i32) };
    let get = |name: &str| find(&browser, name, 40).unwrap_or_else(|| panic!("no {name}"));
    let free = get("Shadow button");
    for (name, wanted) in [
        ("Covered button", false),
        ("Shadow button", true),
        ("Plain button", true),
        ("Grid 5", true),
        ("Grid 1", true),
    ] {
        let el = get(name);
        for busy in [None, Some("Busy 200"), Some("Busy 1000")] {
            let mut all = Vec::new();
            for _ in 0..12 {
                // What was asked last is elsewhere, and answered.
                let _ = lies(&browser, middle(&free));
                pause(60);
                if let Some(busy) = busy {
                    let button = get(busy);
                    // SAFETY: a name.
                    let _ = unsafe { button.perform_action(&CFString::from_static_str("AXPress")) };
                    pause(15);
                }
                all.push(sure(&browser, &el, 500));
                pause(if busy == Some("Busy 1000") { 1000 } else { 250 });
            }
            let count = |v| all.iter().filter(|a| a.0 == v).count();
            println!(
                "LATE sure {name}, {}: right {}, WRONG {}, not known {}; ms {:?}; places {:?}; asked {:?}",
                busy.unwrap_or("quiet"),
                count(Some(wanted)),
                count(Some(!wanted)),
                count(None),
                all.iter().map(|a| a.1.round() as u32).collect::<Vec<_>>(),
                all.iter().map(|a| a.2).collect::<Vec<_>>(),
                all.iter().map(|a| a.3).collect::<Vec<_>>(),
            );
        }
    }
}
