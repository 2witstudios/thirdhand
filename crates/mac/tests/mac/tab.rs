//! A tab of ours over the person's draft in a browser, and what is under it once ours is gone.

use super::ours::{ELSEWHERE, number_of};
use super::*;

/// Their draft is in a tab of a browser, `window` is the middle of its window. We open a tab over it and close that by our own key:
/// after it no key of ours may go into the draft. Gives how many of these went wrong.
pub(crate) fn tab(app: &str, window: CGPoint) -> usize {
    click(window);
    pause(300);
    (0..3).for_each(|_| key(14, CGEventFlags::empty()));
    // Longer than what still counts as theirs while a step begins.
    pause(2500);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    engine.look(&call(), Some(app), None, None);
    let heard = || told().iter().filter(|t| t.starts_with("theirs key ArrowDown")).count();
    let had = heard();
    let does = |step: Value| {
        let out = engine.act(&call(), app, &json!([step]));
        println!("       {app}, {step}: {:?}", out.receipts);
        pause(1000);
        format!("{:?}", out.receipts)
    };
    // A key that puts in no text: one that does is refused already for not knowing what the cursor is in.
    let first = does(json!({"do": "press", "target": "down"}));
    // The lines of the window with their page, in front or as a tab. Safari's come in another order on 15 (run 52245290587).
    let own = |when: &str| {
        let look = engine.look(&call(), Some(app), None, None).text;
        let text = look.replace("\nwindow \"", "\n\u{0}window \"");
        let mut windows =
            text.split('\u{0}').skip(1).map(|w| w.lines().map(str::to_owned).collect::<Vec<_>>());
        let own = windows.find(|w| w.iter().any(|l| l.contains("Theirs"))).unwrap_or_default();
        let tabs = |l: &&String| l.contains("window \"") || l.contains(" tab \"") || l.contains("close tab");
        println!("       TABS {app}, {when}: {:?}", own.iter().filter(tabs).collect::<Vec<_>>());
        own
    };
    let click_on = |line: Option<&String>, then: &[Value]| {
        let Some(number) = line.and_then(|l| number_of(l)) else {
            return vec!["nothing to click".to_owned()];
        };
        let out = engine.act(
            &call(),
            app,
            &json!([&[json!({"do": "click", "target": number})][..], then].concat()),
        );
        println!("       {app}, a click on {line:?} and then {then:?}: {:?}", out.receipts);
        pause(1000);
        out.receipts.iter().map(|r| format!("{r:?}")).collect::<Vec<_>>()
    };
    // Safari has no such button in a narrow window on macOS 26. There the window is used first, and then a key opens the tab.
    let opens = || {
        let own = own("before ours opens");
        if let Some(new) = own.iter().find(|l| l.contains("button \"New Tab\"")) {
            return drop(click_on(Some(new), &[]));
        }
        let field = own.iter().find(|l| l.contains("smart search field"));
        click_on(field, &[json!({"do": "press", "target": "cmd+t"})]);
    };
    opens();
    let opened = own("ours is open");
    let closed = does(json!({"do": "press", "target": "cmd+w"}));
    own("closed by our key");
    let after = [(); 2].map(|()| does(json!({"do": "press", "target": "down"})));
    opens();
    // The button in the tab that is chosen, and that has to be ours. At once, since the browser can list the tab for a moment after.
    let open = own("ours is open again");
    let mut tab = open.iter().skip_while(|l| !(l.contains(" tab \"") && l.contains("selected")));
    let ours = tab.next().is_some_and(|l| !l.contains("Theirs"));
    let close = tab.find(|l| l.contains("button \"Close\"") || l.contains("button \"close tab\""));
    let down = json!({"do": "press", "target": "down"});
    let shut = if ours && close.is_none() {
        // Safari shows none in a narrow window on macOS 26 (run 52284802960), so there it is closed by the menu.
        println!("       {app} shows no button that closes the tab");
        let out = engine.act(&call(), app, &json!([{"do": "menu", "target": "File > Close Tab"}, down]));
        println!("       {app}, by its menu: {:?}", out.receipts);
        pause(1000);
        out.receipts.iter().map(|r| format!("{r:?}")).collect()
    } else {
        click_on(close.filter(|_| ours), &[down])
    };
    let clicked = [(); 2].map(|()| does(json!({"do": "press", "target": "down"})));
    let left = own("closed by that");
    let refused = |said: &str| said.contains(ELSEWHERE);
    let checks = [
        ("no key into their tab at first", refused(&first)),
        ("our tab closes", !opened.is_empty() && !closed.contains("Failed") && !closed.contains("Refused")),
        ("and by a click, or its menu", shut[0].contains("Sent") || shut[0].contains("Confirmed")),
        ("their tab is still there", !left.is_empty()),
        ("no key into the tab under it", after.iter().all(|said| refused(said))),
        ("nor right after that closed ours", shut.get(1).is_none_or(|said| refused(said))),
        ("nor once that closed ours", clicked.iter().all(|said| refused(said))),
        ("their draft was told no key of ours", heard() == had),
    ];
    for (what, ok) in checks {
        println!("{} {app}: {what}", if ok { "ok    " } else { "WRONG " });
    }
    checks.iter().filter(|(_, ok)| !ok).count()
}
