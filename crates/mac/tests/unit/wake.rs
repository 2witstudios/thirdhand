use engine::place::Place;
use engine::view::Control;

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
    assert!(!Wake { asked: Some((long_ago, long_ago)), ..Wake::default() }.waits(&view(&[&own]), || false));
}
