//! The person in another window of the same browser, while its window for files waits in the first one, and a window that
//! shows files as they set it.

use super::*;
use objc2_core_graphics::CGEventFlags;
pub(super) use panel::key as press;

/// Where the guard already refuses, so that it doesn't come to the hands.
pub(super) const NO_LEAVE: &str = "no leave";

/// Done by the hands alone, which are to refuse by themselves what the engine wouldn't come to.
pub(super) fn act(t: &Try, view: &View, action: Action) -> Result<Answer, Trouble> {
    let (app, now) = (t.mac.find(t.browser).unwrap(), clock::now());
    let case = Case { app, action, view, marked: false, stood: false, gone: &[], now };
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
        println!("       the guard gives no leave for it");
        return Err(Trouble::Cannot(NO_LEAVE));
    };
    t.mac.act(permit, clock::now() + LONGEST_CALL)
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

/// For 20 s after a step without a control, such as a menu item's, or a touch of the person's in the browser, it can't be told which page
/// asked. What the row before did, or this one itself, isn't to count (run 52647684286: unknown each time on 15 and 26 after a menu item).
const PAST: Duration = Duration::from_secs(21);

/// Opens the window for files, and once more if it can't be told which page asked. How its button is called and how it shows files.
fn opens_known(t: &Try) -> (String, String) {
    let known =
        |t: &Try| t.until("the window for files", |v| v.file_windows.first().map(|w| w.page.is_some()));
    let first = t.opens();
    if known(t) {
        return first;
    }
    // As the button was pressed Safari didn't say in time that it draws the page, and then the file goes to nobody (macOS 26, run
    // 52630946614).
    println!("       NOT KNOWN which page asks, so it is opened once more");
    t.cancels();
    std::thread::park_timeout(Duration::from_secs(12));
    let again = t.opens();
    println!("       it is known then: {}", known(t));
    again
}

/// The page that asks is in sight, and right under its window lies another one of the same browser. A file is chosen by its rows all the same.
pub(super) fn over_another(t: &mut Try, made: &str, file: &Path) {
    *t.wants.lock().unwrap() = "";
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    window::over_another(run);
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(PAST);
    let under = |t: &Try| {
        let is = |v: &View| v.pageless.iter().any(|(_, why)| *why == Some(engine::COVERED));
        t.until("the windows of it", |v| Some(is(v)))
    };
    let (open, view) = opens_known(t);
    let before = under(t);
    for step in ["Downloads", made, "real", "proof.txt"] {
        println!("       {step}: asked {:?}", t.row(step));
    }
    // Safari's window with its start page may not count as one that should have a page.
    if !(before && under(t)) {
        println!(
            "       NOT SHOWN: no other window was told as covered before the first click and after the last"
        );
    }
    t.hands_over(&open, &format!("a window under it, {view}"), file);
    t.cancels();
    // The next row needs a letter to go there.
    window::under_no_more(run);
}

/// Safari's button can stay disabled until it is in front, and no front can be lent where the person is already. Then
/// it is theirs to press, and nobody is asked for nothing. Their new window may be `loads` old and change while the question stands
/// there: the question is about the file, and comes once. If it works from behind all the same, that is fine too.
pub(super) fn another_window(t: &mut Try, file: &Path, loads: Duration) {
    *t.wants.lock().unwrap() = "";
    std::thread::park_timeout(PAST);
    let (open, view) = opens_known(t);
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    window::hangs(run, "one window");
    t.row("proof.txt");
    // What was done to it before can bring it forward for 3 s, and that would be our doing.
    std::thread::park_timeout(Duration::from_secs(4));
    let _ = Command::new("open").args(["-a", t.browser]).status();
    std::thread::park_timeout(Duration::from_secs(1));
    // Command-N.
    press(45, CGEventFlags::MaskCommand);
    std::thread::park_timeout(loads);
    let there = form::in_front();
    window::hangs(run, "the person in another");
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
        "       the person in another window, {loads:?} old, {view}: {}",
        if told { "they are to press it" } else { "from behind" }
    );
    let right = (told || went) && stayed && out.borrowed.is_empty() && there.contains(t.browser);
    t.check(
        &format!("the person in another window of it, {loads:?} old"),
        right,
        &(&there, &asked, &came, &out.borrowed, &out.text),
    );
    window::aside(run);
    t.cancels();
    println!("       the page's button is told again: {:?}", t.button());
}

/// After a row that is red: closes the window for files as an agent does, or else as the person can. Whether it is known to be gone.
pub(super) fn closes(t: &Try) -> bool {
    let cancels = || catch_unwind(AssertUnwindSafe(|| t.cancels())).is_ok();
    cancels() || {
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        // Escape.
        press(53, CGEventFlags::empty());
        std::thread::park_timeout(Duration::from_secs(4));
        cancels()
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
        // Raised alone, Chrome's gets no keyboard (run 52432080961).
        let raised = !own || panel::raise(run);
        let window = window::has_the_keyboard(run);
        println!("       the letter goes to {window:?}");
        let there = raised && window.is_some_and(|window| window.starts_with("Shop") == own);
        let _ = panel::writes(run, "as they press a letter");
        press(0, CGEventFlags::empty());
        std::thread::park_timeout(Duration::from_millis(500));
        let _ = Command::new("open").arg(&t.theirs_at).status();
        std::thread::park_timeout(Duration::from_secs(1));
        t.opens();
        let page = t.until("the window for files", |v| v.file_windows.first().map(|w| w.page.clone()));
        let when = if own { "in the window with the page" } else { "in another window" };
        t.check(&format!("they pressed a letter {when}"), there && page.is_none() == own, &(there, &page));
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
