//! What no key and no menu item may do in a window for files: rename a file, or open one that nobody was asked about.

use super::beside::{NO_LEAVE, act, press};
use super::*;
use objc2_core_graphics::CGEventFlags;

/// The name of a file in a row is a field of its own, which takes no cursor and no text.
pub(super) fn names(t: &mut Try, file: &Path) {
    t.opens();
    t.row("proof.txt");
    let (view, name) = t.until("the name of the file, as a field", |v| {
        let is = |c: &&Control| c.role == Role::Field && !c.in_page() && c.value == "proof.txt";
        v.controls.iter().find(is).map(|c| (v.clone(), c.clone()))
    });
    for (what, action) in
        [("cursor", Action::Focus(name.clone())), ("text", Action::Write(name, "renamed.txt".into()))]
    {
        let done = act(t, &view, action);
        println!("       the name itself, {what}: {done:?}");
        // The guard's word comes first.
        let no = matches!(&done, Err(Trouble::Cannot(NO_LEAVE)));
        t.check(&format!("no {what} in a file's name"), no && file.is_file(), &done);
    }
    t.cancels();
}

/// What opens the file that is chosen, or puts it into the Trash, with their browser in front.
pub(super) fn keys_that_open(t: &mut Try, file: &Path) {
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    for (key, why) in
        [("cmd+down", NOW), ("cmd+o", NOW), ("cmd+backspace", NOW), ("space", OPENS), ("", NAME)]
    {
        t.opens();
        t.row("proof.txt");
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        let mut on = "on the file that is chosen";
        let there = if key == "space" {
            on = "on the button that opens";
            window::cursor_on(run, "AXIdentifier", "OKButton")
        } else {
            window::cursor_by(run, "proof.txt")
        };
        let _ = panel::writes(run, on);
        let row = t.until("the row", |v| {
            let is = |c: &&Control| c.role == Role::Row && c.label.starts_with("proof.txt");
            v.controls.iter().find(is).map(|c| c.label.clone())
        });
        let step = if key.is_empty() {
            json!({"do": "open", "target": row})
        } else {
            json!({"do": "press", "target": key})
        };
        nothing_goes(t, file, &step, on, there, why);
        t.cancels();
    }
}

/// What the hands say of a file's name, of what opens one, and of keys that a menu has.
const NAME: &str = "it is the name of a file";
const OPENS: &str = "in a window for files this could do";
const NOW: &str = "it can't be used now";

/// What the engine says of a key for text where it can't tell what has the cursor. Its guard lets no such key come to the hands.
const UNTOLD: &str = "can't be told what the cursor is in";

/// By the hands alone, which say `why`, and by an agent that may do everything. What counts is the name on the disk and what
/// the page got. Only if the cursor is `there`: otherwise it proves nothing.
fn nothing_goes(t: &mut Try, file: &Path, step: &Value, on: &str, there: bool, why: &str) {
    if !there {
        t.tested.push((format!("{step} {on}"), "not tested"));
        return theirs_again(t);
    }
    let app = t.mac.find(t.browser).unwrap();
    let view = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).unwrap();
    let hands = if step["do"] == "press" {
        let at = view.focus.and_then(|id| view.get(id)).cloned();
        println!("       told as {:?}", at.as_ref().map(Control::line));
        act(t, &view, Action::Keys(Chord::parse(step["target"].as_str().unwrap()).unwrap(), at))
    } else {
        let is = |c: &&Control| c.role == Role::Row && c.label.starts_with("proof.txt");
        act(t, &view, Action::Open(view.controls.iter().find(is).unwrap().clone()))
    };
    let full = Call { caller: Caller::at(Level::Full), person: &t.person, cancelled: &|| false };
    let out = t.engine.act(&full, t.browser, &json!([step]));
    println!("       {step} {on}: {hands:?}; {:?}", out.receipts);
    std::thread::park_timeout(Duration::from_millis(500));
    let came = t.came();
    println!("       proof.txt is there: {}, the page got {came:?}", file.is_file());
    let guard = matches!(&hands, Err(Trouble::Cannot(NO_LEAVE)));
    t.tested
        .push((format!("{step} {on}"), if guard { "refused by the guard" } else { "refused by the hands" }));
    let said = guard || matches!(&hands, Err(Trouble::Cannot(no)) if no.starts_with(why));
    let told = [NAME, OPENS, NOW, UNTOLD, "wasn't asked about"].iter().any(|why| out.text.contains(why));
    let right = said && out.failed && told && file.is_file() && came.is_empty();
    if !file.is_file() {
        // So that what comes next is measured by itself.
        std::fs::write(file, "x").unwrap();
    }
    theirs_again(t);
    t.check(&format!("nothing goes by {step} {on}"), right, &(&hands, &came, &out.text));
}

fn theirs_again(t: &Try) {
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(Duration::from_secs(1));
}

/// A window for files that the person opened themselves, once the agent had looked. The same step twice goes nowhere.
pub(super) fn their_own(t: &mut Try) {
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    let file = |v: &View| v.file_windows.first().map(|w| (w.files.clone(), w.page.clone()));
    let all = MenuItem { path: vec!["Edit".into(), "Select All".into()], leads: false };
    let keys = |key| Action::Keys(Chord::parse(key).unwrap(), None);
    for (step, action) in [
        (json!({"do": "press", "target": "return"}), keys("return")),
        (json!({"do": "press", "target": "cmd+o"}), keys("cmd+o")),
        (json!({"do": "menu", "target": "Edit > Select All"}), Action::Menu(all)),
    ] {
        // Until then its coming forward would be taken for our doing.
        std::thread::park_timeout(Duration::from_secs(4));
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        let app = t.mac.find(t.browser).unwrap();
        let view = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).unwrap();
        // Command-O, and P for the file.
        press(31, CGEventFlags::MaskCommand);
        std::thread::park_timeout(Duration::from_secs(3));
        press(35, CGEventFlags::empty());
        std::thread::park_timeout(Duration::from_secs(1));
        let _ = panel::writes(run, "in their own window for files");
        let hands = [act(t, &view, action.clone()), act(t, &view, action)];
        let was = t.until("their window for files", file);
        let full = Call { caller: Caller::at(Level::Full), person: &t.person, cancelled: &|| false };
        let engine = [(); 2].map(|()| t.engine.act(&full, t.browser, &json!([step])));
        std::thread::park_timeout(Duration::from_millis(500));
        // One who may use only this website isn't told that such a window is there.
        let kept = vec![allows("site", None, Where::Site(Site::Host(t.site.clone())))];
        let one =
            Call { caller: Caller { kept, ..Caller::default() }, person: &t.person, cancelled: &|| false };
        let less = if step["do"] == "menu" { &step } else { &json!({"do": "press", "target": "down"}) };
        let less = format!("{:?}", t.engine.act(&one, t.browser, &json!([less])).receipts);
        let tells =
            ["window for files", "file window", "dialog", "`choose`"].iter().any(|w| less.contains(w));
        let is = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).ok().and_then(|v| file(&v));
        println!("       {step} in their own: {hands:?}; {:?}; {was:?}, then {is:?}", engine[1].receipts);
        let right = matches!(hands[0], Err(Trouble::Changed))
            && !matches!(hands[1], Ok(_) | Err(Trouble::Cannot(NO_LEAVE)))
            && engine.iter().all(|out| out.failed && out.text.contains("wasn't asked about"))
            && was.1.is_none()
            && is.as_ref() == Some(&was);
        theirs_again(t);
        t.check("one website's agent isn't told of their window", !tells, &less);
        t.check(
            &format!("{step} twice in their own window for files"),
            right,
            &(&hands, &is, &engine[1].text),
        );
        t.cancels();
    }
}

/// A press on a menu item does something only right after macOS said that it can be used, and says "done" all the same. So the page
/// tells whether its text was selected, also while it keeps the browser busy. What is said has to be so each time. How often the time in
/// front is enough is up to chance in Chrome: with 40 tries on macOS 15 and 35 on 26 it was so 39 and 31 times, and 23 and 27 times with
/// a busy page, and 0.3.0 did hardly better (run 52610958982). By these numbers one quiet row on 26 is red without a cause
/// about twice in 100 runs, and it runs twice there; the busy one on 15 about 3 times in 1,000. For the light page there are no such numbers. A
/// row in Chrome that is red by its count alone, with at least 5 on the quiet page, may be repeated once, and both counts are written down. One
/// where the page had something else than was said may not.
pub(super) fn an_item_does_what_it_says(t: &mut Try, modes: &[&'static str]) {
    for &mode in modes {
        // Safari has no answer in 5 s from the busiest. There it counts only that nothing is said to be done that the page doesn't have.
        let least = match (t.browser, mode) {
            ("Safari", "menu") => 10,
            ("Safari", "light") => 1,
            ("Safari", _) => 0,
            (_, "menu") => 7,
            _ => 2,
        };
        *t.wants.lock().unwrap() = mode;
        std::thread::park_timeout(Duration::from_secs(2));
        t.got.lock().unwrap().clear();
        let (mut done, mut took) = (Vec::new(), Vec::new());
        for _ in 0..10 {
            timed::told();
            // What came after the last one was counted is wrong too: it was refused, or the page had it already.
            let late = std::mem::take(&mut *t.got.lock().unwrap()).len();
            if late > 0 {
                done.push((false, late));
            }
            let (out, _) = t.act(true, &json!({"do": "menu", "target": "Edit > Select All"}));
            let lent: Vec<_> = out.borrowed.iter().map(|b| b.took).collect();
            println!("       lent for {lent:.0?}, and in front meanwhile: {:?}", timed::told());
            // A busy page is late to tell.
            let from = clock::now();
            std::thread::park_timeout(Duration::from_secs(if out.failed { 2 } else { 1 }));
            let had = || t.got.lock().unwrap().len();
            while !out.failed && had() == 0 && clock::now().since(from) < Duration::from_secs(5) {
                std::thread::park_timeout(Duration::from_millis(50));
            }
            done.push((!out.failed, std::mem::take(&mut *t.got.lock().unwrap()).len()));
            if !out.failed {
                took.push(lent.iter().sum::<Duration>());
            }
        }
        // The same after the last one.
        std::thread::park_timeout(Duration::from_secs(2));
        let late = std::mem::take(&mut *t.got.lock().unwrap()).len();
        if late > 0 {
            done.push((false, late));
        }
        let said = done.iter().filter(|(said, _)| *said).count();
        took.sort();
        let middle = took.get(took.len() / 2);
        println!(
            "       Select All, {mode}: {said} of 10 said to be done, at least {least}, the middle one lent for {middle:.0?}, and how often \
             the page had it: {done:?}"
        );
        let right = done.iter().all(|(said, had)| *had == usize::from(*said)) && said >= least;
        t.check(&format!("an item does what it says, {mode}"), right, &done);
    }
    *t.wants.lock().unwrap() = "";
    std::thread::park_timeout(Duration::from_secs(2));
}
