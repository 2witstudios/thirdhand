//! An app that has the front by our doing is asked back until it is back, and only that long. macOS can't be made to pass
//! over a request, so the form is lent the front and only what would ask again is started.

use front::back::see_it_back;

use super::*;

/// Longer than it goes on asking.
fn stays_long(pid: u32) {
    (0..11).for_each(|_| stays(pid));
}

/// Nobody does anything.
pub(super) fn alone(form: &Form) {
    assert!(lend(form));
    let from = clock::now();
    see_it_back(form.theirs.into(), front::now());
    form::wait("their app to be back", || shows(form.theirs).then_some(()));
    let took = clock::now().since(from);
    println!("       back after {took:?}");
    assert!((90..350).contains(&took.as_millis()), "one request, 0.1 s after the first");
    stays(form.theirs);
}

/// They click on the form's title, once they can have seen it.
pub(super) fn they_click(form: &Form) {
    assert!(lend(form));
    stays(form.run);
    let high = CGDisplayBounds(CGMainDisplayID()).size.height;
    see_it_back(form.theirs.into(), front::now());
    click(CGPoint::new(300.0, high - 552.0));
    stays_long(form.run);
}

/// They go to another app. A request now would take them out of it.
pub(super) fn they_switch(form: &Form) {
    let finder = Mac::default().find("com.apple.finder").expect("Finder").run;
    assert!(lend(form));
    see_it_back(form.theirs.into(), front::now());
    assert!(quirks::bring_without_windows(finder));
    let finder = u32::try_from(finder).unwrap();
    form::wait("Finder in front", || shows(finder).then_some(()));
    stays_long(finder);
}
