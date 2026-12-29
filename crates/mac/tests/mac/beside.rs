//! The person in another window of the same browser, while its window for files waits in the first one, and a window that
//! shows files as they set it.

use super::*;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};

/// Done by the hands alone, which are to refuse by themselves what the engine wouldn't come to.
fn act(t: &Try, view: &View, action: Action) -> Result<Answer, Trouble> {
    let (app, now) = (t.mac.find(t.browser).unwrap(), clock::now());
    let case = Case { app, action, view, marked: false, stood: false, gone: &[], now };
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
        println!("       the guard gives no leave for it");
        return Err(Trouble::Cannot("no leave"));
    };
    t.mac.act(permit, clock::now() + LONGEST_CALL)
}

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
        let no = matches!(&done, Err(Trouble::Cannot(why)) if why.contains("it is the name of a file"));
        t.check(&format!("no {what} in a file's name"), no && file.is_file(), &done);
    }
    t.cancels();
}

/// The person clicked into the name, in their browser in front. No key goes there, by the hands alone and by an agent that may
/// do everything. What counts is the name on the disk and what the page got.
pub(super) fn keys_in_a_name(t: &mut Try, file: &Path) {
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    let copied = "printf pasted | pbcopy";
    let _ = Command::new("sh").args(["-c", copied]).status();
    for (key, why) in [("return", NAME), ("x", NAME), ("backspace", NAME), ("cmd+v", NAME)] {
        t.opens();
        t.row("proof.txt");
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        panel::click(run, "proof.txt", 2);
        let mut way = "a click";
        let mut there = panel::focus(run, "clicked twice");
        if !there {
            println!("       the cursor is put there: {}", panel::cursor_in(run, "proof.txt"));
            std::thread::park_timeout(Duration::from_millis(500));
            (way, there) = ("AXFocused", panel::focus(run, "put there"));
        }
        println!("       {key} in a name, by {way}");
        nothing_goes(t, file, &json!({"do": "press", "target": key}), "in a file's name", there, why);
        t.cancels();
    }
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
            panel::cursor_on(run, "AXIdentifier", "OKButton")
        } else {
            panel::cursor_by(run, "proof.txt")
        };
        let _ = panel::focus(run, on);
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
const OPENS: &str = "it could give the website a file";
const NOW: &str = "it can't be used now";

/// By the hands alone, which say `why`, and by an agent that may do everything. What counts is the name on the disk and what
/// the page got. Only if the cursor is `there`: otherwise it proves nothing.
fn nothing_goes(t: &mut Try, file: &Path, step: &Value, on: &str, there: bool, why: &str) {
    t.tested.push((format!("{step} {on}"), there));
    if !there {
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
    let said = matches!(&hands, Err(Trouble::Cannot(no)) if no.starts_with(why));
    let told = [NAME, OPENS, NOW, "wasn't asked about"].iter().any(|why| out.text.contains(why));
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

/// A window that came since the last read: Return would go to it, and nobody has judged that.
pub(super) fn unread(t: &mut Try) {
    // Chrome's button says another name once its window was cancelled, so it is read anew each time.
    let read = |t: &Try| {
        let button = t.button();
        t.until("the page at rest", |v| {
            let press = v.controls.iter().find(|c| c.label == button).cloned();
            press.filter(|_| v.file_windows.is_empty()).map(|press| (v.clone(), Action::Press(press)))
        })
    };
    let item = MenuItem { path: vec!["Made up".into(), "Not there".into()], leads: false };
    // Whether a browser takes a press right after its last window has gone. Only counted.
    let quick = (0..3).filter(|_| {
        t.opens();
        t.cancels();
        let (view, press) = read(t);
        let pressed = act(t, &view, press);
        std::thread::park_timeout(Duration::from_secs(4));
        let app = t.mac.find(t.browser).unwrap();
        let read = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
        let came = read.is_ok_and(|v| !v.file_windows.is_empty());
        println!("       a press right after a window has gone: {pressed:?}, one came: {came}");
        t.cancels();
        came
    });
    println!("       right after a window has gone, one came {} times of 3", quick.count());
    std::thread::park_timeout(Duration::from_secs(1));
    for key in ["return", "down", ""] {
        let (view, press) = read(t);
        // With the cursor where it is in the page: that is all the engine goes by for such a key.
        let at = view.focus.and_then(|id| view.get(id)).cloned();
        let what = match key {
            "" => Action::Menu(item.clone()),
            key => Action::Keys(Chord::parse(key).unwrap(), at),
        };
        let pressed = act(t, &view, press);
        println!("       the button of the page: {pressed:?}");
        std::thread::park_timeout(Duration::from_secs(5));
        let done = act(t, &view, what);
        let came = t.came();
        let there = t.until("the window for files", |v| v.file_windows.first().cloned());
        let right = matches!(done, Err(Trouble::Changed)) && came.is_empty() && there.page.is_some();
        t.check("nothing goes to a window that nobody read", right, &(pressed, done, came, there.page));
        t.cancels();
        t.until("the page alone", |v| v.file_windows.is_empty().then_some(()));
        std::thread::park_timeout(Duration::from_secs(1));
    }
}

/// The same as an agent does it, with a key to follow: that key goes nowhere, and where no window came the receipt says so.
pub(super) fn quick(t: &mut Try, file: &Path) {
    for _ in 0..3 {
        t.opens();
        t.cancels();
        t.person.asked.lock().unwrap().clear();
        let steps = json!([{"do": "choose", "target": t.button(), "text": file}, {"do": "press", "target": "return"}]);
        let call = Call { caller: t.caller.clone(), person: &t.person, cancelled: &|| false };
        let out = t.engine.act(&call, t.browser, &steps);
        let (came, asked) = (t.came(), t.person.asked.lock().unwrap().clone());
        let none =
            out.text.contains("no window for files came up") && out.text.contains("press the button again");
        println!("       choose right after a window has gone: one came: {}", !none);
        let right = (none || out.text.contains("by its rows")) && out.receipts.len() == 1;
        let right = right && came.is_empty() && asked.is_empty();
        t.check("no key follows a window that didn't come", right, &(&asked, &came, &out.text));
        t.cancels();
    }
}

/// Safari's button can stay disabled until it is in front, and no front can be lent where the person is already. Then
/// it is theirs to press, and nobody is asked for nothing. If it works from behind all the same, that is fine too.
pub(super) fn another_window(t: &mut Try, file: &Path) {
    *t.wants.lock().unwrap() = "";
    std::thread::park_timeout(Duration::from_secs(3));
    let (open, view) = t.opens();
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    panel::hangs(run, "one window");
    t.row("proof.txt");
    // What was done to it before can bring it forward for 3 s, and that would be our doing.
    std::thread::park_timeout(Duration::from_secs(4));
    let _ = Command::new("open").args(["-a", t.browser]).status();
    std::thread::park_timeout(Duration::from_secs(1));
    // Command-N.
    press(45, CGEventFlags::MaskCommand);
    std::thread::park_timeout(Duration::from_secs(2));
    let there = form::in_front();
    panel::hangs(run, "the person in another");
    let (mut out, mut asked) = t.act(true, &json!({"do": "click", "target": open}));
    if out.text.contains("Ask them to press it") && asked.is_empty() {
        // The other way to that button says the same.
        (out, asked) = t.act(true, &json!({"do": "choose", "target": open, "text": file}));
    }
    let came = t.came();
    let stayed = there == form::in_front();
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(Duration::from_millis(800));
    let told = asked.is_empty() && came.is_empty() && out.text.contains("Ask them to press it");
    let went = t.once(&asked, file) && came == ["proof.txt 1"];
    println!(
        "       the person in another window, {view}: {}",
        if told { "they are to press it" } else { "from behind" }
    );
    let right = (told || went) && stayed && out.borrowed.is_empty() && there.contains(t.browser);
    t.check("the person in another window of it", right, &(&there, &asked, &came, &out.borrowed, &out.text));
    t.cancels();
}

/// A key of the person's, as from the hardware.
fn press(key: u16, held: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), key, down);
        CGEvent::set_flags(key.as_deref(), held);
        CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
    }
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
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        let app = t.mac.find(t.browser).unwrap();
        let view = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).unwrap();
        // Command-O, and P for the file.
        press(31, CGEventFlags::MaskCommand);
        std::thread::park_timeout(Duration::from_secs(3));
        press(35, CGEventFlags::empty());
        std::thread::park_timeout(Duration::from_secs(1));
        let _ = panel::focus(run, "in their own window for files");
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
            && hands[1].is_err()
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

/// They press a letter in one window of the browser, and an upload in the other goes on. In the window that has the page it
/// doesn't, as they may have asked for a file there themselves.
pub(super) fn their_window(t: &mut Try) {
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    for own in [false, true] {
        // Nothing of theirs or ours from before counts by then.
        std::thread::park_timeout(Duration::from_secs(21));
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        if own {
            panel::raise(run);
            std::thread::park_timeout(Duration::from_secs(1));
        }
        let _ = panel::focus(run, "as they press a letter");
        press(0, CGEventFlags::empty());
        std::thread::park_timeout(Duration::from_millis(500));
        let _ = Command::new("open").arg(&t.theirs_at).status();
        std::thread::park_timeout(Duration::from_secs(1));
        t.opens();
        let page = t.until("the window for files", |v| v.file_windows.first().map(|w| w.page.clone()));
        let when = if own { "in the window with the page" } else { "in another window" };
        t.check(&format!("they pressed a letter {when}"), page.is_none() == own, &page);
        t.cancels();
    }
}

/// The next window for files shows them so: 1 is columns, 2 a list and 3 pictures.
pub(super) fn shows(view: &str) {
    for name in ["NSNavPanelFileListModeForOpenMode2", "NSNavPanelFileLastListModeForOpenModeKey"] {
        let _ = Command::new("defaults").args(["write", "-g", name, "-int", view]).status();
    }
}

/// Of a picture there macOS doesn't tell which file it is (run 52336337874, on 15 and 26). So it is no row, a click chooses
/// nothing, and the person has to choose the file or to show them another way.
pub(super) fn pictures(t: &mut Try) {
    shows("3");
    let (_, view) = t.opens();
    t.row("Downloads");
    let picture = t.until("a picture of a file", |v| {
        let its = |c: &&Control| !c.in_page() && c.role == Role::Image && c.label.contains("made-up-");
        v.controls.iter().find(its).map(|c| c.label.clone())
    });
    let (out, asked) = t.act(true, &json!({"do": "click", "target": picture}));
    println!("       a click on {picture:?}: {}", out.text);
    let files = t.until("the window for files", |v| v.file_windows.first().map(|w| w.files.clone()));
    let came = t.came();
    let right = files.is_none()
        && came.is_empty()
        && asked.is_empty()
        && out.text.contains("macOS doesn't tell which file an icon is");
    t.check(&format!("no file by a picture, {view}"), right, &(files, came, asked, &out.text));
    t.cancels();
}

/// `choose` with the path, and then what each answer says comes next, as an agent does it that thinks of nothing itself.
pub(super) fn as_told(t: &mut Try, file: &Path) {
    let mut step = json!({"do": "choose", "target": t.button(), "text": file});
    let (mut clicks, mut all) = (0, Vec::new());
    let out = loop {
        let (out, asked) = t.act(true, &step);
        all.extend(asked);
        let next = |after: &str| {
            let from = &out.text[out.text.find(after)? + after.len()..];
            let from = &from[from.find('{')?..];
            serde_json::Deserializer::from_str(from).into_iter::<Value>().next()?.ok()
        };
        let (Some(click), Some(again)) = (next("Next: "), next(", and then ")) else { break out };
        if clicks == 8 {
            break out;
        }
        clicks += 1;
        // Told by its name in the window, and done as it stands there.
        let target = click["target"].as_str().unwrap_or_default();
        let row = out.text.lines().find(|line| line.trim_start().starts_with(&format!("[{target}]")));
        let (did, asked) = t.act(true, &click);
        println!("       told: Next: {click}, which is {}", row.unwrap_or("not there").trim());
        println!("       done: {}", did.text.lines().nth(1).unwrap_or_default());
        t.check("the click it names works", row.is_some() && !did.failed, &did.text);
        all.extend(asked);
        step = again;
    };
    let came = t.came();
    println!("       choose as it is told: {clicks} clicks, {} questions", all.len());
    let asked = all.iter().filter(|q| q.contains(&format!("the file “{}” on {}", file.display(), t.site)));
    let right = clicks > 0 && came == ["proof.txt 1"] && asked.count() == 1 && all.len() <= 2;
    t.check("choose goes on as each answer says", right, &(&all, &came, &out.borrowed, &out.text));
    t.cancels();
}
