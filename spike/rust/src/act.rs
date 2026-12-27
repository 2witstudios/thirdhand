//! Setting, pressing, choosing, and hearing about changes.
use crate::ax::El;
use crate::session::Session;
use crate::{clock, wall};
use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{CFBoolean, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopDefaultMode};
use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::time::{Duration, Instant};

pub fn set(el: &El, name: &str, value: &CFType) -> AXError { unsafe { el.ax().set_attribute_value(&CFString::from_str(name), value) } }
fn perform(el: &El, action: &str) { unsafe { el.ax().perform_action(&CFString::from_str(action)) }; }

type Heard = Vec<(u64, String, El)>;
/// Events, in the order they came, each with the time it was handed over.
pub struct Observer { observer: CFRetained<AXObserver>, heard: Box<std::cell::RefCell<Heard>> }

unsafe extern "C-unwind" fn callback(_: NonNull<AXObserver>, el: NonNull<AXUIElement>, name: NonNull<CFString>, to: *mut c_void) {
    let now = wall();
    // SAFETY: `to` is the box the observer owns, and callbacks run on its thread only while it runs the loop.
    unsafe { (*to.cast::<std::cell::RefCell<Heard>>()).borrow_mut().push((now, name.as_ref().to_string(), El::of(el.as_ref()))) }
}
impl Observer {
    pub fn new(pid: i32) -> Observer {
        let mut out = null_mut();
        let observer = unsafe {
            assert_eq!(AXObserver::create(pid, Some(callback), NonNull::from(&mut out)), AXError::Success);
            let o = CFRetained::from_raw(NonNull::new(out).unwrap());
            CFRunLoop::current().unwrap().add_source(Some(&o.run_loop_source()), kCFRunLoopDefaultMode);
            o
        };
        Observer { observer, heard: Box::default() }
    }
    pub fn add(&self, el: &El, name: &str) -> bool {
        unsafe { self.observer.add_notification(el.ax(), &CFString::from_str(name), (&raw const *self.heard).cast_mut().cast()) == AXError::Success }
    }
    /// Lets events in for up to this long, or until some came.
    pub fn wait(&self, seconds: f64) { CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, seconds, true); }
    pub fn take(&self) -> Heard { self.heard.take() }
}

/// Sets two fields and reads them back. Gives how long that took, in ns.
pub fn fill(s: &Session, name: &str) -> u64 {
    let t = clock();
    for (field, text) in [("Name", name.to_string()), ("Email", format!("{name}@example.com"))] {
        let el = &s.find(field).el;
        set(el, "AXFocused", CFBoolean::new(true));
        set(el, "AXValue", &CFString::from_str(&text));
        assert_eq!(el.string("AXValue"), text);
    }
    clock() - t
}

/// One contact in HandEntry. Prints how long each part took, in ns, and when the menu opened and closed.
pub fn contact(s: &mut Session, o: &Observer, name: &str) -> String {
    s.read();
    let mut took = vec![fill(s, name)];

    let (t, team) = (clock(), &s.find("Team").el);
    let menu = || team.elements("AXChildren").into_iter().find(|c| c.string("AXRole") == "AXMenu");
    let nap = || std::thread::sleep(Duration::from_millis(1));
    perform(team, "AXPress");
    let end = Instant::now() + Duration::from_secs(2);
    let item = loop {
        let items = menu().map(|m| m.elements("AXChildren")).unwrap_or_default();
        if let Some(i) = items.into_iter().find(|i| i.string("AXTitle") == "Support") { break i }
        assert!(Instant::now() < end, "no menu");
        nap();
    };
    let opened = wall();
    perform(&item, "AXPress");
    while menu().is_some() && Instant::now() < end { nap() }
    let closed = wall();
    took.push(clock() - t);
    assert_eq!(team.string("AXValue"), "Support");

    o.wait(0.0);
    o.take();
    let (t, add) = (clock(), &s.find("Add contact").el);
    perform(add, "AXPress");
    took.push(clock() - t);
    let (want, end) = (format!("Added {name} "), Instant::now() + Duration::from_secs(2));
    let heard = loop {
        o.wait(0.05);
        if o.take().iter().any(|(_, n, el)| n == "AXValueChanged" && el.string("AXValue").starts_with(&want)) { break (clock() - t) as i64 }
        if Instant::now() > end { break -1 }
    };
    format!("{} {} {} {heard} {opened} {closed}", took[0], took[1], took[2])
}

fn everything(el: &El, out: &mut Vec<El>) {
    if out.len() >= 600 { return }
    out.push(el.clone());
    for k in el.elements("AXChildren") { everything(&k, out) }
}

/// Collects events until `stop` says so, then prints them. `names` go to the app, or to each element.
pub fn listen(pid: i32, each: bool, names: &str, stop: &std::sync::atomic::AtomicBool) {
    let (o, s, t) = (Observer::new(pid), Session::new(pid), clock());
    let mut to = vec![s.app.clone()];
    if each { for w in s.windows() { everything(&w, &mut to) } }
    let (mut ok, mut no) = (0, Vec::new());
    for el in &to { for n in names.split(',') { if o.add(el, n) { ok += 1 } else { no.push(n) } } }
    no.sort();
    no.dedup();
    println!("ready {ok} registrations on {} elements in {} ms; refused at least once: {}", to.len(), (clock() - t) / 1_000_000, no.join(","));
    while !stop.load(std::sync::atomic::Ordering::Relaxed) { o.wait(0.1) }
    for (at, name, el) in o.take() {
        let label = [el.string("AXTitle"), el.string("AXDescription")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        println!("{at}\t{name}\t{}\t{}", el.string("AXRole"), label.replace(['\n', '\t'], " "));
    }
    println!(".");
}
