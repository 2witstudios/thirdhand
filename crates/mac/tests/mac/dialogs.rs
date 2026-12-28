//! For a trial only: when the dialogs of real apps come, against the end of the step that asked for them, and whether an Escape of
//! ours then goes to them. The hands' trace says when each window came.

use super::*;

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
                println!("       click {:?}", does(json!({"do": "click", "target": "Utilities"})));
            } else {
                let _ = Command::new("pkill").args(["-x", app]).status();
                pause(1500);
                engine.look(&call(), Some(app), None, None);
                pause(2500);
            }
            let from = clock::now();
            let said = does(json!({"do": "menu", "target": menu}));
            println!("DIALOG {app}, {menu}, {n}: done after {:.0?}, {said:?}", clock::now().since(from));
            // Long enough for a late one, and for the engine to find a person who pauses.
            pause(2500);
            println!(
                "DIALOG {app}, {menu}, {n}: Escape {:?}",
                does(json!({"do": "press", "target": "escape"}))
            );
        }
    }
    0
}
