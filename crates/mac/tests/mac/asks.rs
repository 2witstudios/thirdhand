//! A page of ours over the person's draft asks a question and closes its own tab by the answer. No key and no close button of ours did that, and while the
//! question is open the browser may name no tabs. Found on Windows, where our next Return pressed the button that their cursor was on.

use super::ours::{ELSEWHERE, NOT_SHOWN};
use super::*;

/// Inside a button's own words `close` would be the document's, so it is the window's by name.
pub(crate) const PAGE: &str = r#"<!doctype html><title>Asks</title><input aria-label=Town>
<button onclick="const yes=window.confirm('Is that all?');tell('answered '+yes);if(yes)window.close()">Next</button><script>WHO='asks';TELL</script>"#;

/// Their key opens our page in a tab over their draft, in the window whose middle this is. Gives how many of these went wrong.
pub(crate) fn asks(app: &str, window: CGPoint) -> usize {
    click(window);
    pause(300);
    key(14, CGEventFlags::empty());
    key(100, CGEventFlags::empty());
    comes("asks");
    // Longer than what still counts as theirs while a step begins.
    pause(2500);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let look = |when: &str| {
        let text = engine.look(&call(), Some(app), None, None).text;
        let tells = |l: &&str| ["window", "tab \"", "dialog", "button \"OK"].iter().any(|w| l.contains(w));
        println!("       ASKS {app}, {when}: {:?}", text.lines().filter(tells).collect::<Vec<_>>());
        text
    };
    let act = |steps: Value| {
        let out = engine.act(&call(), app, &steps);
        println!("       {app}, {steps}: {:?}", out.receipts);
        pause(1000);
        out.receipts.iter().map(|r| format!("{r:?}")).collect::<Vec<_>>()
    };
    let count = |what: &str| told().iter().filter(|t| t.starts_with(what)).count();
    look("our page is up");
    // A key of ours goes there, so it isn't refused for something else afterwards.
    act(json!([{"do": "click", "target": "Town"}, {"do": "press", "target": "tab"}]));
    let ours = count("asks key Tab");
    act(json!([{"do": "click", "target": "Next"}]));
    let question = look("it asks");
    let had = count("theirs key Enter");
    let enter = json!({"do": "press", "target": "return"});
    let first = act(json!([{"do": "click", "target": "OK"}, enter]));
    let after = [(); 2].map(|()| act(json!([enter])).concat());
    let left = look("it was answered");
    let refused = |said: &String| said.contains(ELSEWHERE) || said.contains(NOT_SHOWN);
    let checks = [
        ("a key of ours goes into our page before", ours == 1),
        ("our page asks, and is answered", question.contains("\"OK\"") && count("asks answered true") == 1),
        ("its tab is gone, and theirs is up", left.contains("Theirs") && !left.contains("Asks")),
        ("no key right after the answer", first.get(1).is_none_or(refused)),
        ("nor later", after.iter().all(refused)),
        ("their draft was told no Return of ours", count("theirs key Enter") == had),
    ];
    for (what, ok) in checks {
        println!("{} {app}: {what}", if ok { "ok    " } else { "WRONG " });
    }
    checks.iter().filter(|(_, ok)| !ok).count()
}
