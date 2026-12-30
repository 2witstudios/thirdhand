//! Two windows of one browser, and the system's window for files is opened from the older one, which is listed second. A question about
//! that window may name the one it was opened from or none, and never the other one or its website. What could open a file there without
//! its button is refused, and nobody is asked. Return goes to what has the cursor, wherever that is.
//! Not shown red on a Mac: without the mend it was red on Windows only (run 52534571964), and the rule is in the shared code.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, Where};
use engine::{Call, Engine, Limits};
use hands::{Action, App, Control, Hands, LONGEST_CALL, Role, Scope, View};
use mac_hands::{Mac, clock};
use objc2_core_foundation::CFString;
use serde_json::json;

use super::{act, lines, named, raw, show, until};

pub(super) const PAGE: &str =
    "<!doctype html><title>Older</title><p>The older page</p><input type=file aria-label=Photo>";
pub(super) const NEWER: &str =
    "<!doctype html><title>Newer</title><p>The newer page</p><button>Other</button>";

/// Says no, or yes if it is told to, and keeps each question whole.
#[derive(Default)]
struct Person(Mutex<Vec<(String, String)>>, AtomicBool);

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {question:#?}");
        self.0.lock().unwrap().push((question.window.clone(), format!("{question:?}")));
        if self.1.load(Relaxed) { Said::Once } else { Said::No }
    }
}

/// Every app and website, and all else is asked about.
fn caller() -> Caller {
    let rule = |id: &str, place| Rule {
        id: id.into(),
        answer: Answer::Allow,
        what: None,
        place: Some(place),
        control: None,
        exactly: None,
        until: None,
        times: None,
    };
    Caller { kept: vec![rule("apps", Where::AnyApp), rule("sites", Where::AnySite)], ..Caller::default() }
}

/// What the browser's windows are called, in the order in which it lists them.
fn windows(view: &View) -> Vec<&str> {
    view.controls.iter().filter(|c| c.role == Role::Window && c.depth == 0).map(|c| c.words()).collect()
}

/// What no page has, so the system's window too.
fn inside(view: &View) -> impl Iterator<Item = &Control> {
    view.controls.iter().filter(|c| !c.in_page())
}

/// The row of this name in the system's window.
fn row(view: &View, name: &str) -> Option<Control> {
    inside(view).find(|c| c.role == Role::Row && c.words().starts_with(name)).cloned()
}

/// Has this window listed first, as the window for files can bring its own one over the newer one: then the first one would be right.
fn puts_first(mac: &Mac, app: &App, run: i32, one: &str) {
    let first = |v: &View| windows(v).first().is_some_and(|name| name.starts_with(one));
    let view = until(mac, app, "windows", |v| !windows(v).is_empty());
    if !first(&view) {
        println!("       raised, as they were listed as {:?}", windows(&view));
        let window = raw::find(run, "AXWindow", one).expect("the window");
        // SAFETY: an action that every window has.
        let _ = unsafe { window.perform_action(&CFString::from_static_str("AXRaise")) };
    }
    let view = until(mac, app, "that window first", first);
    println!("       the windows, as they are listed: {:?}", windows(&view));
}

/// Return with the cursor in the list of the window for files, which would open the file there. It isn't done, also after a yes, and if
/// anybody is asked the other window isn't named.
fn return_in_the_list(
    browser: &str,
    mac: &Mac,
    app: &App,
    engine: &Engine,
    person: &Person,
    other: &str,
    file: &str,
) -> Option<String> {
    let run = i32::try_from(app.run).unwrap();
    puts_first(mac, app, run, "Older");
    let listed = |[role, _, _, id]: &[String; 4]| {
        id == "open-panel" && ["AXOutline", "AXTable", "AXList", "AXBrowser"].contains(&&**role)
    };
    let end = clock::now() + Duration::from_secs(5);
    let cursor = loop {
        let cursor = raw::cursor(run);
        if cursor.as_ref().is_some_and(listed) || clock::now() > end {
            break cursor;
        }
        std::thread::park_timeout(Duration::from_millis(100));
    };
    println!("       the cursor before Return in the list: {cursor:?}");
    if !cursor.as_ref().is_some_and(listed) {
        return Some(format!("NOT SHOWN, Return in the list: the cursor is in {cursor:?}"));
    }
    // With nothing selected Return would open nothing, and the window would stay open whatever is done.
    let read = mac.read(app, Scope::Whole, clock::now() + LONGEST_CALL);
    let selected = read.map(|v| row(&v, file).map(|c| (c.line(), c.selected)));
    println!("       the file right before Return in the list: {selected:?}");
    if !matches!(selected, Ok(Some((_, true)))) {
        return Some(format!("NOT SHOWN, Return in the list: the file isn't selected: {selected:?}"));
    }
    person.1.store(true, Relaxed);
    let call = Call { caller: caller(), person, cancelled: &|| false };
    let out = engine.act(&call, browser, &json!([{ "do": "press", "target": "return" }]));
    person.1.store(false, Relaxed);
    let asked = std::mem::take(&mut *person.0.lock().unwrap());
    println!("       Return in the list, after a yes: asked {} times, {:?}", asked.len(), out.receipts);
    // One that went would close the window, and the page would have the file.
    std::thread::park_timeout(Duration::from_secs(2));
    let open =
        mac.read(app, Scope::Whole, clock::now() + LONGEST_CALL).map(|v| named(&v, "Cancel").is_some());
    let names = asked.iter().any(|(window, all)| window.contains("Newer") || all.contains(other));
    // The engine's reason and the hands'. By any other no Return was kept from the window.
    let whys = ["that the person wasn't asked about", "this could do what nobody was asked about"];
    let refused = out.failed && whys.iter().any(|why| out.text.contains(why));
    if !refused && matches!(open, Ok(true)) {
        return Some(format!("NOT SHOWN, Return in the list: not refused for what it does: {}", out.text));
    }
    let right = refused && !names && matches!(open, Ok(true));
    println!("       the window for files is open after it: {open:?}");
    (!right).then(|| format!("Return in the list: names the newer one {names}, open {open:?}: {}", out.text))
}

pub(super) fn names(browser: &str, mac: &Mac, app: &App, port: u16) {
    let run = i32::try_from(app.run).unwrap();
    show(browser, port, &format!("http://127.0.0.1:{port}/older"));
    let view = until(mac, app, "the older page", |v| {
        !v.loading && lines(v).iter().any(|l| l.contains("The older page"))
    });
    // The same server under another name is another website.
    let other = format!("localhost:{port}");
    let address = format!("http://{other}/newer");
    if browser == "Safari" {
        let count = windows(&view).len();
        raw::press(&raw::called(run, "AXMenuItem", "New Window").expect("the menu has a new window"));
        println!("       the windows before a new one: {:?}", windows(&view));
        let new = until(mac, app, "a second window", |v| windows(v).len() > count);
        println!("       and with it: {:?}", windows(&new));
        show(browser, port, &address);
    } else {
        let home = std::env::temp_dir().join(format!("thirdhand-web-{port}"));
        let mut open = Command::new("open");
        open.args(["-n", "-a", browser, "--args", "--new-window"]);
        open.arg(format!("--user-data-dir={}", home.display())).arg(&address);
        assert!(open.status().unwrap().success());
    }
    let both = |v: &View| {
        let has = |text: &str| lines(v).iter().any(|l| l.contains(text));
        !v.loading && has("The older page") && has("The newer page")
    };
    until(mac, app, "the newer page", |v| windows(v).iter().any(|w| w.starts_with("Newer")));
    raw::apart(run, "Older");
    let view = until(mac, app, "both windows", both);
    let listed = windows(&view);
    println!("       the windows of {browser}, as it lists them: {listed:?}");
    let at = |name: &str| listed.iter().position(|w| w.starts_with(name));
    assert!(at("Newer") == Some(0) && at("Older").is_some(), "the newer one isn't the first: {listed:?}");

    let file = format!("made-up-{}.txt", std::process::id());
    let downloads = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join("Downloads");
    std::fs::write(downloads.join(&file), "x").unwrap();
    // Safari tells what the button shows, and not its label.
    let is = |c: &&Control| c.role.acts() && (c.label.contains("Photo") || c.label == "no file selected");
    let photo = view.controls.iter().find(is).expect("the button for a file").clone();
    act(mac, app, &view, Action::Press(photo)).unwrap();
    let view = until(mac, app, "the window for files", |v| row(v, "Downloads").is_some());
    println!("       with the window for files: {:?}", windows(&view));
    println!("{}", lines(&view).join("\n"));
    act(mac, app, &view, Action::Press(row(&view, "Downloads").unwrap())).unwrap();
    let view = until(mac, app, "the file in it", |v| row(v, &file).is_some());
    // Its row is called by its size and date too.
    let whole = row(&view, &file).unwrap().words().to_owned();

    // It didn't press the page's button, so it can't tell which page asked, and has to ask about each click there.
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let person = Person::default();
    let mut wrong = Vec::new();
    let mut asks = |does: &str, target: &str, refused: bool| {
        puts_first(mac, app, run, "Newer");
        // Return goes to what has the cursor, so where that is known to be in the newer window a question may name it.
        let cursor = raw::cursor(run);
        println!("       the cursor before it: {cursor:?}");
        let its = |[_, role, name, _]: &[String; 4]| role == "AXWindow" && name.starts_with("Newer");
        let call = Call { caller: caller(), person: &person, cancelled: &|| false };
        let out = engine.act(&call, browser, &json!([{ "do": does, "target": target }]));
        // The engine brings the browser forward in between, which can take the cursor along. The person says no, so no key has gone yet.
        let then = raw::cursor(run);
        println!("       the cursor after it: {then:?}");
        let goes_there = does == "press" && [&cursor, &then].iter().all(|at| at.as_ref().is_some_and(its));
        let asked = std::mem::take(&mut *person.0.lock().unwrap());
        println!("       {does} {target:?}: asked {} times, {:?}", asked.len(), out.receipts);
        // Bringing the browser up can bring the older one over it, and then the first one would be right.
        let after = mac.read(app, Scope::Whole, clock::now() + LONGEST_CALL);
        let after = after.map(|v| windows(&v).into_iter().map(str::to_owned).collect::<Vec<_>>());
        println!("       the windows after it, as they are listed: {after:?}");
        if !after.is_ok_and(|all| all.first().is_some_and(|name| name.starts_with("Newer"))) {
            println!(
                "       NOT SHOWN by {does} {target:?}: the newer window isn't known to be the first any more"
            );
        }
        // That it could give the website a file, or that it can't be used now.
        let says = ["that the person wasn't asked about", "It can't be used now"]
            .iter()
            .any(|why| out.text.contains(why));
        if asked.is_empty() && !(refused && out.failed && says) {
            wrong.push(format!("{does} {target:?}: nothing was asked: {}", out.text));
        }
        for (window, all) in asked {
            if !goes_there && (window.contains("Newer") || all.contains(&other)) {
                wrong.push(format!("{does} {target:?} names the other window: {all}"));
            }
        }
    };
    asks("open", &whole, true);
    until(mac, app, "the file after it", |v| row(v, &file).is_some());
    asks("click", &whole, false);
    let view = until(mac, app, "the file still in it", |v| row(v, &file).is_some());
    act(mac, app, &view, Action::Press(row(&view, &file).unwrap())).unwrap();
    // Each browser calls the button that opens the file in its own way.
    let opens = |v: &View| {
        let all = inside(v).filter(|c| c.role == Role::Button);
        all.map(|c| c.words().to_owned()).find(|name| ["Open", "Upload", "Choose"].contains(&name.as_str()))
    };
    let view = until(mac, app, "the button that opens it", |v| opens(v).is_some());
    asks("click", &opens(&view).unwrap(), false);
    // The key that does the same.
    until(mac, app, "the button still there", |v| opens(v).is_some());
    asks("press", "return", true);
    wrong.extend(return_in_the_list(browser, mac, app, &engine, &person, &other, &file));

    let view = until(mac, app, "the way out", |v| named(v, "Cancel").is_some());
    act(mac, app, &view, Action::Press(named(&view, "Cancel").unwrap())).unwrap();
    std::fs::remove_file(downloads.join(&file)).unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
