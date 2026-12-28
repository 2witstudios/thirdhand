//! Which window of the form a key of ours goes to: never one that can be the person's, and always the dialog that they
//! never touched, whenever it came.

use super::*;

/// What the form has to be told of a key, or that it isn't told of any.
fn pressed(engine: &Engine, form: &form::Form, key: &str) -> (String, Vec<String>) {
    let had = form.told().len();
    let out = engine.act(&call(), "Contract", &json!([{"do": "press", "target": key}]));
    pause(300);
    let told: Vec<_> = form.told().split_off(had);
    println!("       {key}: {:?}, the form was told {told:?}", out.receipts);
    (format!("{:?}", out.receipts), told)
}

fn click_on(engine: &Engine, name: &str) {
    let out = engine.act(&call(), "Contract", &json!([{"do": "click", "target": name}]));
    println!("       click {name}: {:?}", out.receipts);
}

const THEIRS: &str = "The person was in that window last.";
const ANOTHER: &str = "This isn't the window you used last";
const NOTHING: &str = "Nothing in this app was used yet.";

/// Has a step of ours start TextEdit, or open a file in it, and then press a key. What it showed before, the receipt, and what it shows after.
fn new_text(engine: &Engine, file: Option<&str>) -> (String, String, String) {
    let before = engine.look(&call(), Some("TextEdit"), file, None).text;
    pause(2500);
    let shows = || engine.look(&call(), Some("TextEdit"), None, None).text;
    println!("{before}\n{}", shows());
    let before = before + &shows();
    let out = engine.act(&call(), "TextEdit", &json!([{"do": "press", "target": "delete"}]));
    pause(500);
    (before, format!("{:?}", out.receipts), shows())
}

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
    let deleted = || told().iter().filter(|t| t.starts_with("theirs key Backspace")).count();
    let had = deleted();
    let does = |step: Value| {
        let out = engine.act(&call(), app, &json!([step]));
        println!("       {app}, {step}: {:?}", out.receipts);
        pause(1000);
        format!("{:?}", out.receipts)
    };
    let first = does(json!({"do": "press", "target": "delete"}));
    does(json!({"do": "click", "target": "New Tab"}));
    let closed = does(json!({"do": "press", "target": "cmd+w"}));
    let after = [(); 2].map(|()| does(json!({"do": "press", "target": "delete"})));
    let checks = [
        ("no key into their tab at first", first.contains(NOTHING)),
        ("our tab closes", !closed.contains("Click or type into a control")),
        ("no key into the tab under it", after.iter().all(|said| said.contains(NOTHING))),
        ("their draft was told no key of ours", deleted() == had),
    ];
    for (what, ok) in checks {
        println!("{} {app}: {what}", if ok { "ok    " } else { "WRONG " });
    }
    checks.iter().filter(|(_, ok)| !ok).count()
}

/// Gives how many of these went wrong.
pub(crate) fn windows() -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-ours-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let mut wrong = Vec::new();
    let mut check = |what: &str, ok: bool| {
        println!("{} {what}", if ok { "ok    " } else { "WRONG " });
        wrong.extend((!ok).then(|| what.to_owned()));
    };
    let bring = |pid: u32| {
        assert!(mac_hands::quirks::bring_without_windows(pid.into()));
        form::wait("it to be in front", || (form::front() == Some(pid)).then_some(()));
        // The engine wants a person who pauses.
        pause(1200);
    };
    let new = || Engine::new(Arc::new(Mac::default()), Limits::default());

    // The person's only window, and nothing was used in it.
    let form = form::open(&folder, 0);
    let engine = new();
    engine.look(&call(), Some("Contract"), None, None);
    for (who, pid) in [("they are in it", form.run), ("they are in another app", form.theirs)] {
        bring(pid);
        let (said, told) = pressed(&engine, &form, "cmd+s");
        check(&format!("no key into their only window, {who}"), told.is_empty() && said.contains(NOTHING));
    }
    click_on(&engine, "News");
    let (_, told) = pressed(&engine, &form, "cmd+s");
    check("once something was used in it, it is ours", told.iter().any(|t| t == "Save"));

    // They open another one themselves, write in it, and go to another app.
    let second = |form: &form::Form| {
        let asked = Command::new("kill").args(["-USR1", &form.run.to_string()]).status().unwrap();
        assert!(asked.success());
        form::wait("two windows", || form.told().iter().any(|t| t == "two windows").then_some(()));
        pause(500);
        click(placed(form.run, "Second", 620.0));
        pause(200);
        key(14, CGEventFlags::empty());
        pause(1500);
    };
    let in_second = |form: &form::Form| form.told().iter().filter(|t| t.ends_with(" in Second")).count();
    second(&form);
    for who in ["they are in it", "they are in another app"] {
        let (said, told) = pressed(&engine, &form, "cmd+s");
        check(
            &format!("no key into the window they wrote in, {who}"),
            told.is_empty() && said.contains(THEIRS),
        );
        bring(form.theirs);
    }
    drop(form);

    // Their draft was there before us, in a window under ours. Ours closes by our own keys, and then nothing goes into theirs.
    let form = form::open(&folder, 1);
    second(&form);
    bring(form.theirs);
    let engine = new();
    engine.look(&call(), Some("Contract"), None, None);
    let had = in_second(&form);
    let (said, _) = pressed(&engine, &form, "delete");
    check("no key into their draft at first", said.contains(NOTHING) && in_second(&form) == had);
    click_on(&engine, "News");
    let (said, _) = pressed(&engine, &form, "delete");
    check("nor once another window was used", said.contains(ANOTHER) && in_second(&form) == had);
    placed::in_use(form.run, "Contract");
    pause(500);
    let (said, told) = pressed(&engine, &form, "cmd+w");
    check(&format!("our window closes: {said}"), told.iter().any(|t| t == "closed"));
    pause(500);
    for _ in 0..2 {
        let (said, _) = pressed(&engine, &form, "delete");
        check("no key into the draft that was under it", said.contains(NOTHING) && in_second(&form) == had);
    }
    drop(form);

    // A dialog that they never touched takes our Return, also one that comes long after our click.
    for (n, (name, late)) in
        [("Ask", 0), ("Soon", 400), ("Sheet", 2800), ("Slow", 2800)].into_iter().enumerate()
    {
        let form = form::open(&folder, n + 2);
        let engine = new();
        engine.look(&call(), Some("Contract"), None, None);
        let mut renamed = 0;
        for _ in 0..5 {
            click_on(&engine, name);
            form::wait("the question", || {
                let count = |what| form.told().iter().filter(|t| *t == what).count();
                (count("asks") == count("Asked")).then_some(())
            });
            pause(late);
            let (said, told) = pressed(&engine, &form, "return");
            renamed += usize::from(told.iter().any(|t| t == "Renamed"));
            check(&format!("{name}: {said}"), told.iter().any(|t| t == "Renamed"));
        }
        check(&format!("{name}: Return answered it {renamed} times in 5"), renamed == 5);
    }
    // TextEdit brings back what they had written and not saved, also when a step of ours starts it.
    let edits = |file: Option<&str>| new_text(&new(), file);
    assert!(Command::new("open").args(["-a", "TextEdit"]).status().unwrap().success());
    pause(4000);
    key(45, CGEventFlags::MaskCommand);
    pause(1500);
    (0..5).for_each(|_| key(14, CGEventFlags::empty()));
    pause(4000);
    key(12, CGEventFlags::MaskCommand);
    pause(4000);
    let (text, said, after) = edits(None);
    println!("       started by us, TextEdit shows their draft: {}", text.contains("eeeee"));
    let kept =
        !text.contains("eeeee") || said.contains("The cursor may be in a text") && after.contains("eeeee");
    check(&format!("no key into a draft that came back: {said}"), kept);
    let file = folder.join("theirs.txt");
    std::fs::write(&file, "Their words").unwrap();
    let (_, said, after) = edits(file.to_str());
    check(
        &format!("nor into a file that we opened in an app that runs: {said}"),
        !said.contains("Sent") && !said.contains("Confirmed") && after.contains("Their words"),
    );
    let _ = Command::new("pkill").args(["-x", "TextEdit"]).status();
    let _ = std::fs::remove_dir_all(&folder);
    println!("{} {wrong:?}", if wrong.is_empty() { "ok    " } else { "FAILED" });
    wrong.len()
}
