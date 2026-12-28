//! A click of the person's in the very moment in which a key of ours goes out.

use super::*;

/// They click into their window just as a key of ours goes out to ours. How often it ends up in theirs, and whether we are told.
/// `at` are the middles of our window and of theirs, and `tabs` how many of our key arrived in each.
pub(crate) fn gap(app: &str, field: &str, at: [CGPoint; 2], tabs: impl Fn() -> [usize; 2]) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let ours = || {
        click(at[0]);
        // Sooner than that the window counts as theirs.
        pause(2200);
        engine.act(&call(), app, &json!([{"do": "click", "target": field}]));
        // The engine wants a person who pauses.
        pause(1200);
    };
    let press = || engine.act(&call(), app, &json!([{"do": "press", "target": "tab"}]));
    // How long after the call began it arrives, if they do nothing.
    let mut takes = Vec::new();
    for _ in 0..5 {
        ours();
        let (had, from) = (tabs()[0], clock::now());
        let out = std::thread::scope(|all| {
            let out = all.spawn(press);
            while tabs()[0] == had && clock::now().since(from) < Duration::from_secs(2) {
                pause(1);
            }
            takes.push(clock::now().since(from).as_millis() as i64);
            out.join().unwrap()
        });
        println!("       {app}: undisturbed after {:?} ms, {:?}", takes.last(), out.receipts);
    }
    takes.sort_unstable();
    if takes[0] >= 2000 {
        return println!("       GAP {app}: no key of ours goes there, so none can go astray");
    }
    let (middle, mut landed, mut told) = (takes[2], [0; 2], 0);
    for n in (-45..15).step_by(5) {
        ours();
        let had = tabs();
        let out = std::thread::scope(|all| {
            let out = all.spawn(press);
            // The button goes down 20 ms after this click begins.
            pause((middle + n - 20).max(0) as u64);
            click(at[1]);
            out.join().unwrap()
        });
        pause(400);
        let now = tabs();
        let went = [now[0] - had[0], now[1] - had[1]];
        landed = [landed[0] + went[0], landed[1] + went[1]];
        let said = &out.receipts;
        println!("       {app}: clicked {n} ms from it: ours {}, THEIRS {}, {said:?}", went[0], went[1]);
        told += usize::from(went[1] > 0 && !format!("{:?}", out.receipts).contains("Confirmed"));
    }
    println!(
        "       GAP {app}: of 12 keys {} in our window, {} in THEIRS, of which {told} not called confirmed",
        landed[0], landed[1]
    );
}
