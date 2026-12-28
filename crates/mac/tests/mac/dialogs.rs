//! For a trial only: when the dialogs of real apps come, against the end of the step that asked for them, and whether an Escape of
//! ours then goes to them. The hands' trace says when each window came.

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFRetained, CFString};

use super::*;

/// Chooses it as the test itself, for a dialog whose menu our hands may not use yet. Says how that went.
fn choose(app: &str, menu: &str) -> String {
    let out = Command::new("pgrep").args(["-x", app]).output().unwrap();
    let Ok(pid) = String::from_utf8_lossy(&out.stdout).trim().parse::<i32>() else {
        return "not running".into();
    };
    // SAFETY: a number.
    let mut at = placed::ask(&*unsafe { AXUIElement::new_application(pid) }, "AXMenuBar");
    for name in menu.split(" > ") {
        // An item has its menu under it, and that has the items.
        let mut under = at.as_deref().and_then(|el| children(el.downcast_ref()?)).unwrap_or_default();
        if let [one] = &under[..]
            && placed::ask(one, "AXRole").is_some_and(|r| text(&r) == "AXMenu")
        {
            under = children(one).unwrap_or_default();
        }
        let found = under.into_iter().find(|el| placed::ask(el, "AXTitle").is_some_and(|t| text(&t) == name));
        let Some(found) = found else { return format!("no {name}") };
        at = Some(CFRetained::from(&**found));
    }
    let item = at.as_deref().and_then(|el| el.downcast_ref::<AXUIElement>()).unwrap();
    // SAFETY: an action's name.
    format!("{}", unsafe { item.perform_action(&CFString::from_static_str("AXPress")) }.0)
}

pub(crate) fn text(of: &objc2_core_foundation::CFType) -> String {
    of.downcast_ref::<CFString>().map(ToString::to_string).unwrap_or_default()
}

pub(crate) fn children(el: &AXUIElement) -> Option<Vec<CFRetained<AXUIElement>>> {
    let all = placed::ask(el, "AXChildren")?;
    // SAFETY: it is a list of things in a menu, as its documentation says.
    Some(unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(all) }.iter().collect())
}

pub(crate) fn real() -> usize {
    let asks = [
        ("TextEdit", "Format > Font > Show Fonts"),
        ("TextEdit", "File > Page Setup…"),
        ("TextEdit", "File > Open…"),
        ("TextEdit", "TextEdit > Settings…"),
        ("TextEdit", "TextEdit > About TextEdit"),
        ("Finder", "Go > Connect to Server…"),
        ("Finder", "Finder > Settings…"),
        ("Finder", "Finder > About Finder"),
        ("Safari", "Safari > Settings…"),
        ("Safari", "Safari > Clear History…"),
        ("Safari", "Safari > About Safari"),
        ("Calculator", "Calculator > About Calculator"),
        ("Preview", "File > Open…"),
        ("Disk Utility", "Disk Utility > About Disk Utility"),
        ("Script Editor", "File > Open Dictionary…"),
        ("Script Editor", "Script Editor > Settings…"),
    ];
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    for (app, menu) in asks {
        for n in 0..3 {
            // Started by a step of ours each time, so that its menus may be used. Finder always runs, so something is used there.
            let does = |step: Value| engine.act(&call(), app, &json!([step])).receipts;
            if app == "Finder" {
                let _ = Command::new("open").arg("/Applications").status();
                pause(2000);
                engine.look(&call(), Some(app), None, None);
                let look = engine.look(&call(), Some(app), None, None).text;
                let line = look.lines().find(|l| l.contains("Utilities"));
                println!("       click {line:?}");
                if let Some(number) = line.and_then(ours::number_of) {
                    println!("       {:?}", does(json!({"do": "click", "target": number})));
                }
            } else {
                ended::ended(app);
                // Else it brings back the dialog of the time before.
                let keeps = ["write", "-g", "NSQuitAlwaysKeepsWindows", "-bool", "false"];
                let _ = Command::new("defaults").args(keeps).status();
                let _ = Command::new("defaults")
                    .args(["write", "-g", "ApplePersistenceIgnoreState", "-bool", "true"])
                    .status();
                let began = engine.look(&call(), Some(app), None, None).text;
                // Slow on macOS 26. Whatever is asked of it before it is up says nothing of its dialogs.
                form::wait("it to be up", || ended::up(app));
                pause(2500);
                println!("DIALOG {app}, {menu}, {n}: started, {}", began.lines().next().unwrap_or_default());
            }
            let from = clock::now();
            let said = does(json!({"do": "menu", "target": menu}));
            println!("DIALOG {app}, {menu}, {n}: done after {:.0?}, {said:?}", clock::now().since(from));
            if !format!("{said:?}").starts_with("[Sent") {
                println!("DIALOG {app}, {menu}, {n}: the test chose it instead: {}", choose(app, menu));
            }
            // Long enough for a late one, and for the engine to find a person who pauses.
            pause(2500);
            println!(
                "DIALOG {app}, {menu}, {n}: Escape {:?}",
                does(json!({"do": "press", "target": "escape"}))
            );
        }
    }
    // It starts again by itself. Its windows lay over the form of the next test on macOS 15, and the click went into them.
    ended::finder();
    0
}
