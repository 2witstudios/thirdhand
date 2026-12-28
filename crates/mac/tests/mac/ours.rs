//! Which window of the form a key of ours goes to: never one that can be the person's, and always the dialog that our own click opened.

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

const SAYS: &str = "Click the field or a control in the window first.";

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
        check(&format!("no key into their only window, {who}"), told.is_empty() && said.contains(SAYS));
    }
    click_on(&engine, "News");
    let (_, told) = pressed(&engine, &form, "cmd+s");
    check("once something was used in it, it is ours", told.iter().any(|t| t == "Save"));

    // They open another one themselves, and go to another app.
    let asked = Command::new("kill").args(["-USR1", &form.run.to_string()]).status().unwrap();
    assert!(asked.success());
    form::wait("two windows", || form.told().iter().any(|t| t == "two windows").then_some(()));
    pause(500);
    bring(form.theirs);
    let (said, told) = pressed(&engine, &form, "cmd+s");
    check("no key into the window they opened", told.is_empty() && said.contains(SAYS));
    drop(form);

    // What our own click opens takes our Return, also a sheet that comes long after it.
    for (n, (name, late)) in
        [("Ask", 0), ("Soon", 400), ("Sheet", 2800), ("Slow", 2800)].into_iter().enumerate()
    {
        let form = form::open(&folder, n + 1);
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
            if name == "Slow" {
                // Nothing tells whose it is. Something used in it does.
                check(
                    "a dialog that comes long after our step: no key",
                    told.is_empty() && said.contains(SAYS),
                );
                click_on(&engine, "Rename");
            }
        }
        let want = if name == "Slow" { 0 } else { 5 };
        check(&format!("{name}: Return answered it {renamed} times in 5"), renamed == want);
    }
    let _ = std::fs::remove_dir_all(&folder);
    println!("{} {wrong:?}", if wrong.is_empty() { "ok    " } else { "FAILED" });
    wrong.len()
}
