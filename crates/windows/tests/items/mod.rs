//! Items of a menu that every window of the app has.

use serde_json::json;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

use crate::scene::*;
use crate::stage::wait;

/// One that touches no text. Both windows have that menu, and it is the agent's own that gets it.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_item_beside_the_cursor_goes_to_the_agents_window_while_theirs_is_in_front() {
    let s = scene("beside");
    s.mine();
    let own = window("Contract").unwrap();
    s.they_click("Theirs", FIELD);
    pause(2200);
    // In front isn't always on top, and where the agent's lies over it, taking the first window would look right.
    let on_top = window("Theirs").unwrap();
    // SAFETY: a window of the test's form, which stays where and as large as it is.
    unsafe { SetWindowPos(on_top, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }
        .unwrap();
    wait(&s.form.hands, "their window on top", || order()[0] == on_top.0 as isize);
    let theirs = Watch::new(on_top);
    let out = s.act(json!([{ "do": "menu", "target": "Actions > Refresh" }]));
    println!("it said {out}");
    pause(300);
    assert!(theirs.stayed(), "their window didn't stay in front: {out}");
    assert!(window("Theirs").is_some(), "theirs got it: {out}");
    assert!(window("Refreshed").is_some_and(|w| w == own), "the agent's didn't get it: {out}");
    assert_eq!((text("Refreshed").as_str(), text("Theirs").as_str()), ("mine", "their words"), "{out}");
}
