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

fn middle(el: &AXUIElement) -> CGPoint {
    let (mut at, mut size) = (CGPoint::default(), CGSize::default());
    let (place, large) = (ask(el, "AXPosition").unwrap(), ask(el, "AXSize").unwrap());
    // SAFETY: each is what its name says, and the places are ours to write to.
    unsafe {
        let is = place.downcast_ref::<AXValue>().unwrap();
        assert!(is.value(AXValueType::CGPoint, NonNull::from(&mut at).cast()));
        let is = large.downcast_ref::<AXValue>().unwrap();
        assert!(is.value(AXValueType::CGSize, NonNull::from(&mut size).cast()));
    }
    CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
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

fn say(mut of: Vec<f64>) -> String {
    of.sort_by(f64::total_cmp);
    let n = of.len();
    let over = [20.0, 40.0, 80.0, 150.0, 300.0].map(|ms| of.iter().filter(|t| **t > ms).count());
    println!("LATE all of it: {:?}", of.iter().map(|t| t.round() as u32).collect::<Vec<_>>());
    format!(
        "median {:.0}, slowest tenth {:.0}, slowest {:.0} ms; over 20, 40, 80, 150, 300 ms: {over:?} of {n}",
        of[n / 2],
        of[n * 9 / 10],
        of[n - 1]
    )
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
    let (covered, free) = (get("Covered button"), get("Shadow button"));
    // And with a page that has other things to do.
    for busy in ["Busy 50", "Busy 200", "Busy 1000"] {
        let mut wrong = Vec::new();
        for _ in 0..5 {
            let view = read(mac, app);
            pause(300);
            act(mac, app, &view, Action::Press(named(&view, busy).unwrap())).unwrap();
            pause(25);
            let (from, mut last) = (clock::now(), 0.0);
            while clock::now().since(from) < Duration::from_millis(1600) {
                if is_in(lies(&browser, middle(&covered)), &covered) {
                    last = clock::now().since(from).as_secs_f64() * 1000.0;
                }
                pause(3);
            }
            wrong.push(last);
            let _ = lies(&browser, middle(&free));
            pause(200);
        }
        println!("LATE covered, the page has {busy}: wrong for {}", say(wrong));
        // What the hands make of it while the page is busy.
        let (mut asked, mut took) = (0, Vec::new());
        for _ in 0..10 {
            let _ = lies(&browser, middle(&free));
            pause(200);
            let view = read(mac, app);
            act(mac, app, &view, Action::Press(named(&view, busy).unwrap())).unwrap();
            let from = clock::now();
            let said = act(mac, app, &view, Action::Press(named(&view, "Covered button").unwrap()));
            took.push(clock::now().since(from).as_secs_f64() * 1000.0);
            asked += usize::from(matches!(said, Err(Trouble::NeedsFront(_))));
            println!("LATE   {said:?}");
            pause(1200);
        }
        println!("LATE hands, the page has {busy}: the front asked for {asked} of 10; took {}", say(took));
    }
}
