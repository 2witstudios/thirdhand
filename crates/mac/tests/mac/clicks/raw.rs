//! Trial: what the browser names in the middle of the covered button, on a quiet page and on a busy one.
use std::ptr::{NonNull, null};

use hands::{Action, App};
use mac_hands::{Mac, clock};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGPoint, CGSize};

use super::super::{act, named};
use super::{pause, read};

fn get(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = null();
    // SAFETY: `out` is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn text(el: &AXUIElement, name: &'static str) -> String {
    get(el, name).and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string())).unwrap_or_default()
}

fn find(el: &AXUIElement, deep: usize) -> Option<CFRetained<AXUIElement>> {
    let all = get(el, "AXChildren")?.downcast::<CFArray>().ok()?;
    // SAFETY: Accessibility gives a list of elements for this.
    let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
    all.iter().find_map(|one| {
        let is = ["AXTitle", "AXDescription"].iter().any(|n| text(&one, n) == "Covered button");
        if is && text(&one, "AXRole") == "AXButton" { return Some(one) }
        if deep == 0 { None } else { find(&one, deep - 1) }
    })
}

pub(super) fn tells(mac: &Mac, app: &App) {
    let view = read(mac, app);
    // SAFETY: takes any number.
    let el = unsafe { AXUIElement::new_application(app.run as i32) };
    let Some(button) = find(&el, 40) else { return println!("RAW no covered button") };
    let (mut at, mut size) = (CGPoint::default(), CGSize::default());
    let [place, wide] = ["AXPosition", "AXSize"].map(|n| get(&button, n).unwrap().downcast::<AXValue>().unwrap());
    // SAFETY: each is a value of that kind, and the places are ours to write to.
    unsafe {
        place.value(AXValueType::CGPoint, NonNull::from(&mut at).cast());
        wide.value(AXValueType::CGSize, NonNull::from(&mut size).cast());
    }
    let (x, y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
    for busy in [false, true, true, true] {
        if busy {
            act(mac, app, &view, Action::Press(named(&view, "Busy 500").unwrap())).unwrap();
            pause(40);
        }
        let from = clock::now();
        let mut all = Vec::new();
        for _ in 0..6 {
            let began = clock::now();
            let mut out: *const AXUIElement = null();
            // SAFETY: as above, and it is an element.
            let found = unsafe {
                let _ = el.copy_element_at_position(x as f32, y as f32, NonNull::from(&mut out));
                NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
            };
            let is = found.map(|f| {
                if f == button { return "THE COVERED BUTTON".to_owned() }
                format!("{} {:?} {:?}", text(&f, "AXRole"), text(&f, "AXTitle"), text(&f, "AXDescription"))
            });
            all.push(format!("{:.0?}: {is:?} in {:.0?}", began.since(from), clock::now().since(began)));
            pause(40);
        }
        println!("RAW page busy {busy}: {}", all.join("; "));
        pause(800);
    }
}
