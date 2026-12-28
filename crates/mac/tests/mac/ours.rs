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

/// The number that a line of a look gives its control, such as `e7`.
pub(crate) fn number_of(line: &str) -> Option<String> {
    Some(line.split_once('[')?.1.split_once(']')?.0.to_owned())
}

fn click_on(engine: &Engine, name: &str) {
    let out = engine.act(&call(), "Contract", &json!([{"do": "click", "target": name}]));
    println!("       click {name}: {:?}", out.receipts);
}

const THEIRS: &str = "The person was in that window last.";
pub(crate) const ELSEWHERE: &str = "the app's cursor isn't known to be in the window you work in";
pub(crate) const DRAFT: &str = "the cursor may be in a field that has text in it already";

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
    let after = [(); 2].map(|()| does(json!({"do": "press", "target": "delete"})));
    opens();
    // The button in the tab that is chosen, and that has to be ours. At once, since the browser can list the tab for a moment after.
    let open = own("ours is open again");
    let mut tab = open.iter().skip_while(|l| !(l.contains(" tab \"") && l.contains("selected")));
    let ours = tab.next().is_some_and(|l| !l.contains("Theirs"));
    let close = tab.find(|l| l.contains("button \"Close\"") || l.contains("button \"close tab\""));
    let shut = click_on(close.filter(|_| ours), &[json!({"do": "press", "target": "delete"})]);
    let clicked = [(); 2].map(|()| does(json!({"do": "press", "target": "delete"})));
    let left = own("closed by our click");
    // Refused by the rule, or before it because the look doesn't show what has the cursor.
    let refused =
        |said: &str| said.contains(ELSEWHERE) || said.contains("The cursor is somewhere that isn't shown");
    let checks = [
        ("no key into their tab at first", refused(&first)),
        ("our tab closes", !opened.is_empty() && !closed.contains("Failed") && !closed.contains("Refused")),
        ("and by a click", shut[0].contains("Sent") || shut[0].contains("Confirmed")),
        ("their tab is still there", !left.is_empty()),
        ("no key into the tab under it", after.iter().all(|said| refused(said))),
        ("nor right after a click closed ours", shut.get(1).is_none_or(|said| refused(said))),
        ("nor once a click closed ours", clicked.iter().all(|said| refused(said))),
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
        // An app that comes sooner after a step of ours counts as brought by that, and goes back.
        pause(1000);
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
        check(&format!("no key into their only window, {who}"), told.is_empty() && said.contains(ELSEWHERE));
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
    check("no key into their draft at first", said.contains(ELSEWHERE) && in_second(&form) == had);
    click_on(&engine, "News");
    let (said, _) = pressed(&engine, &form, "delete");
    check("nor once another window was used", said.contains(ELSEWHERE) && in_second(&form) == had);
    placed::in_use(form.run, "Contract");
    pause(500);
    let (said, told) = pressed(&engine, &form, "cmd+w");
    check(&format!("our window closes: {said}"), told.iter().any(|t| t == "closed"));
    pause(500);
    for _ in 0..2 {
        let (said, _) = pressed(&engine, &form, "delete");
        check("no key into the draft that was under it", said.contains(ELSEWHERE) && in_second(&form) == had);
    }
    drop(form);

    // They write in the window that we used, and then open a dialog in it.
    let form = form::open(&folder, 2);
    let engine = new();
    click_on(&engine, "News");
    bring(form.run);
    click(placed(form.run, "Contract", 0.0));
    key(15, CGEventFlags::MaskCommand);
    form::wait("their dialog", || form.told().iter().any(|t| t == "asks").then_some(()));
    pause(1500);
    let (said, told) = pressed(&engine, &form, "return");
    check("their own dialog isn't answered", told.is_empty() && said.contains(THEIRS));
    drop(form);

    // We answered a dialog by a click. The app keeps its window and shows the same one again, this time for them.
    let form = form::open(&folder, 10);
    let engine = new();
    let count = |what: &str| form.told().iter().filter(|t| *t == what).count();
    click_on(&engine, "Soon");
    form::wait("our dialog", || (count("asks") == 1).then_some(()));
    // A button in a tab's own item can have closed that tab, whatever the list of tabs says.
    let look = engine.look(&call(), Some("Contract"), None, None).text;
    check(&format!("the form has a tab: {look}"), look.contains("tab \"Tune\""));
    click_on(&engine, "Mute");
    form::wait("the click in the tab", || (count("Muted") == 1).then_some(()));
    let (said, _) = pressed(&engine, &form, "return");
    check(
        &format!("no key after a click in a tab's own item: {said}"),
        count("Renamed") == 0 && said.contains(ELSEWHERE),
    );
    click_on(&engine, "Rename");
    form::wait("the answer to ours", || (count("Renamed") == 1).then_some(()));
    engine.look(&call(), Some("Contract"), None, None);
    bring(form.run);
    click(placed(form.run, "Contract", 0.0));
    key(2, CGEventFlags::MaskCommand);
    form::wait("their dialog", || (count("asks") == 2).then_some(()));
    pause(2500);
    let (said, _) = pressed(&engine, &form, "return");
    check(
        &format!("a dialog that we used before isn't ours when they open it: {said}"),
        count("Renamed") == 1 && said.contains(ELSEWHERE),
    );
    drop(form);

    // Their window on top, and we ask for the front, or give a command.
    let form = form::open(&folder, 3);
    let engine = new();
    click_on(&engine, "News");
    second(&form);
    let had = in_second(&form);
    let steps = json!([{"do": "front"}, {"do": "press", "target": "delete"}]);
    let out = engine.act(&call(), "Contract", &steps);
    pause(300);
    check(&format!("no key after the front: {:?}", out.receipts), in_second(&form) == had);
    let export = json!([{"do": "menu", "target": "File > Export > As text"}]);
    let exports = || form.told().iter().filter(|t| *t == "Export").count();
    let out = engine.act(&call(), "Contract", &export);
    pause(300);
    check(&format!("no command in their window: {:?}", out.receipts), exports() == 0);
    // It is all there is on the screen, and minimised.
    key(46, CGEventFlags::MaskCommand);
    form::wait("it to be minimised", || form.told().iter().any(|t| t == "minimised").then_some(()));
    pause(1500);
    click(placed(form.run, "Contract", 0.0));
    key(46, CGEventFlags::MaskCommand);
    pause(2000);
    let out = engine.act(&call(), "Contract", &export);
    pause(300);
    check(&format!("no command while theirs are minimised: {:?}", out.receipts), exports() == 0);
    drop(form);

    // They wrote in a window and put it away before we came. It is there all the same, and not a new one when it is back, also if it
    // goes and comes between two steps of ours. That the cursor is in a text would be another refusal.
    for (n, (how, away)) in
        [("minimised", "AXMinimized"), ("on a desktop of its own", "AXFullScreen")].into_iter().enumerate()
    {
        let form = form::open(&folder, n + 8);
        second(&form);
        let theirs = placed::window(form.run, "Second");
        let puts = |is: bool| {
            placed::tell(&theirs, away, is);
            pause(3000);
            if is {
                bring(form.theirs);
                pause(1500);
            } else {
                placed::tell(&theirs, "AXMain", true);
                pause(1000);
            }
        };
        puts(true);
        let engine = new();
        engine.look(&call(), Some("Contract"), None, None);
        let had = in_second(&form);
        for when in ["before we came", "between two steps"] {
            click_on(&engine, "News");
            puts(false);
            check(&format!("{how}: theirs is in use again"), placed::has_keys(form.run, &theirs));
            let (said, told) = pressed(&engine, &form, "return");
            check(
                &format!("no key into theirs that was {how} {when}: {said}"),
                told.is_empty() && said.contains(ELSEWHERE) && in_second(&form) == had,
            );
            puts(true);
        }
    }

    // A dialog that they never touched takes our Return, also one that comes long after our click. If the cursor is in a field with a
    // name in it, only once something was used there.
    for (n, (name, late)) in
        [("Ask", 0), ("Soon", 400), ("Sheet", 2800), ("Slow", 2800)].into_iter().enumerate()
    {
        let form = form::open(&folder, n + 4);
        let engine = new();
        engine.look(&call(), Some("Contract"), None, None);
        let (mut renamed, mut refused) = (0, 0);
        for _ in 0..5 {
            click_on(&engine, name);
            form::wait("the question", || {
                let count = |what| form.told().iter().filter(|t| *t == what).count();
                (count("asks") == count("Asked")).then_some(())
            });
            pause(late);
            let (mut said, mut told) = pressed(&engine, &form, "return");
            // A sheet is in the window that we used.
            if said.contains(DRAFT) {
                refused += 1;
                let look = engine.look(&call(), Some("Contract"), None, None).text;
                let field = look.lines().find(|l| l.contains("New name")).and_then(number_of);
                let field = field.unwrap_or_else(|| panic!("no field in {look}"));
                engine.act(&call(), "Contract", &json!([{"do": "click", "target": field}]));
                (said, told) = pressed(&engine, &form, "return");
            }
            renamed += usize::from(told.iter().any(|t| t == "Renamed"));
            check(&format!("{name}: {said}"), told.iter().any(|t| t == "Renamed"));
        }
        let asked_first = if name == "Ask" { 5 } else { 0 };
        check(
            &format!(
                "{name}: Return answered it {renamed} times in 5, and was refused {refused} times at first"
            ),
            renamed == 5 && refused == asked_first,
        );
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
    let kept = !text.contains("eeeee") || said.contains(DRAFT) && after.contains("eeeee");
    check(&format!("no key into a draft that came back: {said}"), kept);
    let file = folder.join("theirs.txt");
    std::fs::write(&file, "Their words").unwrap();
    let (_, said, after) = edits(file.to_str());
    check(
        &format!("nor into a file that we opened in an app that runs: {said}"),
        !said.contains("Sent") && !said.contains("Confirmed") && after.contains("Their words"),
    );
    let _ = Command::new("pkill").args(["-x", "TextEdit"]).status();
    pause(3000);
    // An app that we started takes a key first of all, and the new window it opens by that too. Without a window it takes a command.
    let engine = new();
    engine.look(&call(), Some("TextEdit"), None, None);
    pause(2500);
    let does = |step: Value| {
        let out = engine.act(&call(), "TextEdit", &json!([step]));
        println!("       TextEdit, {step}: {:?}", out.receipts);
        pause(1500);
    };
    does(json!({"do": "press", "target": "cmd+n"}));
    does(json!({"do": "press", "target": "q"}));
    let shows = || engine.look(&call(), Some("TextEdit"), None, None).text;
    let text = shows();
    check(&format!("cmd+n and a letter arrive in an app that we started: {text}"), text.contains("\"q\""));
    for _ in 0..6 {
        let text = shows();
        let shut =
            text.lines().find(|l| l.contains("close window") || l.contains("Delete")).and_then(number_of);
        let Some(shut) = shut else { break };
        does(json!({"do": "click", "target": shut}));
    }
    does(json!({"do": "menu", "target": "File > New"}));
    println!("       File > New without a window: {}", shows());
    let _ = Command::new("pkill").args(["-x", "TextEdit"]).status();
    let _ = std::fs::remove_dir_all(&folder);
    println!("{} {wrong:?}", if wrong.is_empty() { "ok    " } else { "FAILED" });
    wrong.len()
}
