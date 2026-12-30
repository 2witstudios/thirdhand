//! What the test for files asks of the window past our hands: when its button is awake, what it hangs on, and the cursor put in it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use engine::front::Borrowed;
use hands::Moment;
use mac_hands::{clock, front};
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFBoolean, CFRetained, CFString};

use super::panel::{find, get};

// Only a little of it is used here.
#[allow(dead_code)]
#[path = "raw.rs"]
mod raw;
#[allow(dead_code)]
#[path = "seen.rs"]
mod seen;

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

/// Prints where all windows lie if this says that a page is covered.
pub(crate) fn if_covered(said: &str, app: Option<hands::App>) {
    if let Some(app) = app.filter(|_| said.contains(engine::COVERED)) {
        seen::lies(i32::try_from(app.run).unwrap());
    }
}

/// Puts the window with the page exactly over the one other of this app that it leaves.
pub(crate) fn over_another(run: i32) {
    raw::beside(run, "Shop", 1);
    std::thread::park_timeout(Duration::from_secs(1));
    raw::laid(run, "Shop", [0.0, 0.0]);
    super::panel::raise(run);
}

/// The other one is where it was before, with the keyboard in it.
pub(crate) fn under_no_more(run: i32) {
    aside(run);
    raw::raises_another(run, "Shop");
}

/// Has a piece of the window with the page show, and one of each other window of this app.
pub(crate) fn aside(run: i32) {
    raw::apart(run, "Shop");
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
