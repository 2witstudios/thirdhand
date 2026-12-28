//! Items of a menu that every window of the app has.

use serde_json::json;

use crate::scene::*;

/// One that touches no text. Both windows have that menu, and it is the agent's own that gets it.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_item_beside_the_cursor_goes_to_the_agents_window_while_theirs_is_in_front() {
    let s = scene("beside");
    s.mine();
    let own = window("Contract").unwrap();
    s.they_click("Theirs", FIELD);
    pause(2200);
    let on_top = window("Theirs").unwrap();
    assert_eq!(order()[0], on_top.0 as isize, "theirs isn't on top, so nothing is shown here: {:?}", order());
    let theirs = Watch::new(on_top);
    let out = s.act(json!([{ "do": "menu", "target": "Actions > Refresh" }]));
    println!("it said {out}");
    pause(300);
    assert!(theirs.stayed(), "their window didn't stay in front: {out}");
    assert!(window("Theirs").is_some(), "theirs got it: {out}");
    assert!(window("Refreshed").is_some_and(|w| w == own), "the agent's didn't get it: {out}");
    assert_eq!((text("Refreshed").as_str(), text("Theirs").as_str()), ("mine", "their words"), "{out}");
}
