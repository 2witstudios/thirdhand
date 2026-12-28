//! What is refused while the person is in another window of the same app, and goes once they have left it.

use super::*;

/// While they are in another window of Safari its fields take nothing, and once they have left it they do. Gives whether that is wrong.
pub(crate) fn safari(engine: &Engine, window: CGPoint) -> bool {
    let steps = json!([{"do": "type", "target": "City", "text": "Bergen"}]);
    let types = || format!("{:?}", engine.act(&call(), "Safari", &steps).receipts);
    click(window);
    pause(1200);
    let there = types();
    pause(1000);
    ended::finder();
    pause(1200);
    let left = types();
    let ok = there.contains("another window of Safari is in use") && left.contains("Sent");
    println!("{} Safari: {there}, and once they have left it {left}", if ok { "ok    " } else { "WRONG " });
    !ok
}
