//! Fields that give their app the text only as they are left. What does an app save that was given a text from behind? It counts what the
//! app's model holds, and not what the field shows. The same with the person's own keys, to compare.

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString};

use super::*;

const FIELDS: [&str; 7] = ["Plain", "Ends", "Edited", "Bound", "Count", "Price", "Title"];

/// The thing with this label, somewhere in the app's windows.
fn find(el: &AXUIElement, label: &str, deep: usize) -> Option<CFRetained<AXUIElement>> {
    let all = placed::ask(el, "AXChildren")?;
    // SAFETY: it is a list of things in a window, as its documentation says.
    let all = unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(all) };
    let is = |el: &AXUIElement| {
        let text = |name| placed::ask(el, name)?.downcast_ref::<CFString>().map(ToString::to_string);
        text("AXRole").as_deref() == Some("AXTextField")
            && ["AXDescription", "AXTitle"].into_iter().any(|n| text(n).as_deref() == Some(label))
    };
    let found = all.iter().find(|el| is(el));
    found.or_else(|| if deep == 0 { None } else { all.iter().find_map(|el| find(&el, label, deep - 1)) })
}

/// Gives how many of ours an app didn't save, of those that a person's keys do.
pub(crate) fn fields() -> usize {
    // What an earlier test left open would lie over the fields.
    for app in ["Safari", "Google Chrome"] {
        let _ = Command::new("pkill").args(["-x", app]).status();
    }
    let folder = std::env::temp_dir().join(format!("thirdhand-left-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build_one(&folder, "left/main.swift", &["Fields"]);
    let book = folder.join("book.txt");
    let open = || {
        let _ = Command::new("pkill").args(["-x", "Fields"]).status();
        let _ = std::fs::remove_file(&book);
        let _ = std::fs::remove_file(folder.join("book.txt.pid"));
        pause(500);
        let app = folder.join("Fields.app");
        assert!(Command::new("open").arg("-g").arg(app).arg("--args").arg(&book).status().unwrap().success());
        let pid = folder.join("book.txt.pid");
        let run: u32 = form::wait("the fields", || std::fs::read_to_string(&pid).ok()?.parse().ok());
        pause(1500);
        run
    };
    let told = || std::fs::read_to_string(&book).unwrap_or_default();
    // What the model holds for this field, by the last line that says so.
    let holds = |field: &str| {
        let told = told();
        let last = told.lines().rfind(|l| l.contains("Plain="))?.to_owned();
        last.split(' ').find_map(|w| w.strip_prefix(&format!("{field}=")).map(str::to_owned))
    };
    let saves = |by: &dyn Fn()| {
        let had = told().lines().count();
        by();
        form::wait("it to be saved", || (told().lines().count() > had).then_some(()));
    };
    let mut lost = 0;

    // The person: the cursor in the field, a key, and a save without leaving it.
    for by in ["Cmd+K", "a click on Save"] {
        let run = open();
        let text = told();
        let at: Vec<f64> = text.split_whitespace().skip(2).take(2).map(|n| n.parse().unwrap()).collect();
        for field in FIELDS {
            assert!(Command::new("kill").args(["-USR1", &run.to_string()]).status().unwrap().success());
            pause(700);
            click_front(run);
            key(26, CGEventFlags::empty());
            pause(400);
            saves(&|| match by {
                "Cmd+K" => key(40, CGEventFlags::MaskCommand),
                _ => click(CGPoint::new(at[0], at[1])),
            });
            println!("LEFT the person, {by}, {field}: saved {:?} of 7", holds(field));
        }
        println!("       {}", told().replace('\n', "\n       "));
    }

    // Ours, one field at a time, since the next one takes the cursor from the one before.
    for (by, save) in [
        ("click Save", json!({"do": "click", "target": "Save"})),
        ("menu Keep", json!({"do": "menu", "target": "File > Keep"})),
        ("click Finish", json!({"do": "click", "target": "Finish"})),
    ] {
        open();
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Fields"), None, None);
        for (n, field) in FIELDS.into_iter().enumerate() {
            let text = (40 + n).to_string();
            let out =
                engine.act(&call(), "Fields", &json!([{"do": "type", "target": field, "text": text}, save]));
            pause(500);
            let saved = holds(field);
            let ok = saved.as_deref() == Some(&text);
            lost += usize::from(!ok);
            println!(
                "LEFT {} ours, {by}, {field}: saved {saved:?} of {text}, {:?}",
                if ok { "ok" } else { "LOST" },
                out.receipts
            );
        }
    }

    // What else would have the field give it: each from behind, by Accessibility alone.
    let yes = |to: bool| -> &'static CFBoolean { CFBoolean::new(to) };
    let name = CFString::from_static_str;
    let ways: [(&str, &[&str]); 6] = [
        ("value", &["value"]),
        ("focus, value", &["focus", "value"]),
        ("value, confirm", &["value", "confirm"]),
        ("focus, value, confirm", &["focus", "value", "confirm"]),
        ("focus, value, unfocus", &["focus", "value", "unfocus"]),
        ("focus, value, window focus", &["focus", "value", "window"]),
    ];
    for (way, does) in ways {
        let run = open();
        // SAFETY: a number.
        let app = unsafe { AXUIElement::new_application(run as i32) };
        for (n, field) in FIELDS.into_iter().enumerate() {
            let Some(el) = find(&app, field, 8) else { panic!("no {field}") };
            let text = (60 + n).to_string();
            // SAFETY: each attribute is given what it takes.
            let said: Vec<_> = does
                .iter()
                .map(|what| unsafe {
                    match *what {
                        "value" => {
                            el.set_attribute_value(name("AXValue").as_ref(), &CFString::from_str(&text))
                        }
                        "focus" => el.set_attribute_value(name("AXFocused").as_ref(), yes(true)),
                        "unfocus" => el.set_attribute_value(name("AXFocused").as_ref(), yes(false)),
                        "confirm" => el.perform_action(name("AXConfirm").as_ref()),
                        _ => {
                            let window = placed::window(run, "Fields");
                            window.set_attribute_value(name("AXFocused").as_ref(), yes(true))
                        }
                    }
                })
                .map(|e| e.0)
                .collect();
            pause(300);
            let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
            engine.act(&call(), "Fields", &json!([{"do": "click", "target": "Save"}]));
            pause(300);
            let front = form::front() == Some(run);
            println!(
                "LEFT way {way}, {field}: saved {:?} of {text}, said {said:?}, in front {front}",
                holds(field)
            );
        }
    }
    let _ = Command::new("pkill").args(["-x", "Fields"]).status();
    let _ = std::fs::remove_dir_all(&folder);
    println!("{} fields that are left: {lost} not saved", if lost == 0 { "ok    " } else { "FAILED" });
    lost
}

/// The signal has it come forward, and macOS doesn't always let it.
fn click_front(run: u32) {
    if form::front() != Some(run) {
        assert!(mac_hands::quirks::bring_without_windows(run.into()));
        form::wait("the fields in front", || (form::front() == Some(run)).then_some(()));
        pause(300);
    }
}
