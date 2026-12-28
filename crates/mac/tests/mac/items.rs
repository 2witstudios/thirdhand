//! The person has the cursor in a field of the form with something half typed there, and is in their own app. A menu's item that puts something in at the cursor goes
//! to the agent's own field, or nowhere. What doesn't, as Find and Cmd+S, goes.

use super::*;

const REFUSED: &str = "Click your field there first";

/// Gives how many of these went wrong. The form is the one with two fields, 12.
pub(crate) fn steps(folder: &std::path::Path) -> usize {
    let form = form::open(folder, 12);
    let mut wrong = 0;
    let field = |label: &str| labelled(form.run, label);
    let date = json!({"do": "menu", "target": "Insert > Date"});
    // It is behind and shows a button that does nothing to a text.
    let plain = json!({"do": "click", "target": "Plain"});
    let writes = json!({"do": "type", "target": "Its", "text": "Oslo"});
    for (what, first, then, its, done) in [
        ("a date where only they have a cursor", &plain, date.clone(), "", None),
        ("a date with a field of the agent's", &writes, date, "OsloDATE", Some("Date")),
        (
            "an item that nobody knows, with a field of the agent's",
            &writes,
            json!({"do": "menu", "target": "Stamp > Today"}),
            "OsloDATE",
            Some("Date"),
        ),
        ("Find", &plain, json!({"do": "menu", "target": "Edit > Find…"}), "", Some("Find")),
        ("Cmd+S", &plain, json!({"do": "press", "target": "cmd+s"}), "", Some("Save")),
    ] {
        bring(form.run);
        pause(300);
        for label in ["Its", "Mine"] {
            click(middle(&field(label)));
            pause(150);
            // The form has no Select All. No text here is longer.
            (0..12).for_each(|_| key(DELETE, CGEventFlags::empty()));
            pause(100);
        }
        (0..3).for_each(|_| key(Q, CGEventFlags::empty()));
        pause(200);
        let (theirs, agents) = (field("Mine"), field("Its"));
        let ready = text(&theirs) == "qqq" && text(&agents).is_empty();
        bring(form.theirs);
        // Longer than what still counts as theirs while a step begins.
        pause(2500);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let had = form.told().len();
        let out = engine.act(&call(), "Contract", &json!([first, then]));
        pause(300);
        let told = form.told().split_off(had);
        let (kept, wrote) = (text(&theirs), text(&agents));
        bring(form.run);
        pause(400);
        key(K, CGEventFlags::empty());
        pause(300);
        let after = text(&theirs);
        println!("       {:?}, the form was told {told:?}", out.receipts);
        let went = match done {
            Some(done) => told.iter().any(|t| t == done) && !out.text.contains(REFUSED),
            None => out.text.contains(REFUSED) && !told.iter().any(|t| t == "Date"),
        };
        let ok = ready && went && kept == "qqq" && wrote == its && after == "qqqk";
        println!(
            "{} {what}: ready {ready}, as it has to go {went}, their field held {kept:?} and after their letter {after:?}, the agent's {wrote:?}",
            if ok { "ok    " } else { "WRONG " }
        );
        wrong += usize::from(!ok);
    }
    wrong
}
