use engine::place::Place;
use engine::view::{Control, Role};

use super::*;

#[test]
fn a_read_counts_once_the_page_is_there_and_grows_no_more() {
    let own = Control::default();
    let page = Control { place: Place::page("https://example.com/", None), ..Control::default() };
    let view = |controls: &[&Control]| View {
        controls: controls.iter().map(|c| (*c).clone()).collect(),
        ..View::default()
    };
    assert!(!Wake::default().waits(&view(&[&own]), || false), "an app without pages");
    let mut wake = Wake { asked: Some((clock::now(), clock::now())), ..Wake::default() };
    assert!(wake.waits(&view(&[&own]), || false) && wake.waits(&view(&[&own]), || false));
    assert!(
        wake.waits(&view(&[&own, &page]), || false) && wake.waits(&view(&[&own, &page, &page]), || false)
    );
    assert!(!wake.waits(&view(&[&own, &page, &page]), || false));
    let mut other = Wake::default();
    assert!(other.waits(&view(&[&own]), || true), "Safari says itself that one comes");
    assert!(!other.waits(&view(&[&own]), || false) && other.bare.is_none(), "or that none does");
    assert!(!other.waits(&view(&[&own, &page]), || panic!("it has its page, so nothing is asked")));
    wake.pages = true;
    assert!(wake.waits(&view(&[&own]), || false), "a new tab has no page yet");
    assert!(!wake.waits(&view(&[&own, &page]), || false) && wake.bare.is_none());
    assert!(!wake.waits(&view(&[]), || false), "no window, no page");
    let mut starts = Wake { asked: Some((clock::now(), clock::now())), ..Wake::default() };
    assert!(
        !starts.waits(&view(&[]), || false) && starts.asked.is_none() && !starts.done,
        "it has no window yet"
    );
    let long_ago = Moment(clock::now().0 - quirks::PAGES * 2);
    wake.bare = Some(long_ago);
    assert!(!wake.waits(&view(&[&own]), || false), "a tab whose page crashed has none for good");
    assert!(!wake.misses(&view(&[&own])).is_empty(), "and that is said, however long it has been");
    assert!(!Wake { asked: Some((long_ago, long_ago)), ..Wake::default() }.waits(&view(&[&own]), || false));
}

/// One window's page doesn't stand for that of another.
#[test]
fn every_window_that_should_hold_a_page_has_to_have_one() {
    let window = Control { role: Role::Window, ..Control::default() };
    let page = Control { place: Place::page("https://example.com/", None), depth: 1, ..Control::default() };
    let button = Control { role: Role::Button, depth: 1, ..Control::default() };
    let dialog = Control { role: Role::Dialog, ..Control::default() };
    let mut wake = Wake { pages: true, ..Wake::default() };
    let mut says = |controls: &[&Control], cut: bool| {
        let controls = controls.iter().map(|c| (*c).clone()).collect();
        let view = View { controls, cut, ..View::default() };
        !wake.waits(&view, || false) && !wake.misses(&view).is_empty()
    };
    assert!(!says(&[&window, &button, &page], false));
    assert!(says(&[&window, &button, &page, &window, &button], false), "the second has none");
    assert!(says(&[&window, &button, &window, &page], false), "nor has the first");
    assert!(!says(&[&window, &button, &window, &page], true), "it may be in what wasn't read");
    assert!(!says(&[&window, &page, &dialog, &button], false), "a dialog of the browser's own holds none");
    assert!(!says(&[], false), "no window, no page");
    let native = View { controls: vec![window, button], ..View::default() };
    assert!(Wake::default().misses(&native).is_empty(), "an app without pages");
}
