//! What the test for files asks of the window past our hands: when its button is awake, what it hangs on, and the cursor put in it.

use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use engine::front::Borrowed;
use hands::Moment;
use mac_hands::{clock, front};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFBoolean, CFRetained, CFString, CGPoint};

use super::panel::{elements, find, get};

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

/// What the window of this app is called that has the keyboard.
pub(crate) fn has_the_keyboard(run: i32) -> Option<String> {
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let window = get(&app, "AXFocusedWindow")?.downcast::<AXUIElement>().ok()?;
    title(&window)
}

fn title(el: &AXUIElement) -> Option<String> {
    get(el, "AXTitle")?.downcast::<CFString>().ok().map(|v| v.to_string())
}

/// Moves the other windows of this app to the right, so that a strip of the one with the page shows. Safari puts a new one right over
/// it, and a page that nothing can be seen of isn't told (run 52584617311).
pub(crate) fn aside(run: i32) {
    // SAFETY: any number will do.
    let app = unsafe { AXUIElement::new_application(run) };
    let of_the_page = |el: &AXUIElement| title(el).is_some_and(|title| title.starts_with("Shop"));
    let at = |el: &AXUIElement| {
        let (mut at, value) = (CGPoint::new(0.0, 0.0), get(el, "AXPosition")?.downcast::<AXValue>().ok()?);
        // SAFETY: a point is read into a point, and the kind is checked by the call.
        unsafe { value.value(AXValueType::CGPoint, NonNull::from(&mut at).cast()) }.then_some(at)
    };
    let all = elements(&app, "AXWindows");
    let Some(page) = all.iter().find(|w| of_the_page(w)).and_then(|w| at(w)) else {
        return println!("       the window with the page isn't there");
    };
    for other in all.iter().filter(|w| !of_the_page(w)) {
        let mut to = CGPoint::new(page.x + 150.0, page.y);
        // SAFETY: a point is given as a point.
        let done = unsafe {
            let to = AXValue::new(AXValueType::CGPoint, NonNull::from(&mut to).cast()).unwrap();
            other.set_attribute_value(&CFString::from_str("AXPosition"), &to)
        };
        println!("       {:?} is put aside: {done:?}, from {page:?} to {:?}", title(other), at(other));
    }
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
