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
    let mut last = "";
    for (app, menu) in asks {
        if app != last {
            let _ = Command::new("open").args(["-g", "-a", app]).status();
            pause(6000);
            if app == "TextEdit" {
                let out = engine.act(&call(), app, &json!([{"do": "menu", "target": "File > New"}]));
                println!("       {app}: {:?}", out.receipts);
            }
        }
        last = app;
        for n in 0..3 {
            let from = clock::now();
            let out = engine.act(&call(), app, &json!([{"do": "menu", "target": menu}]));
            println!(
                "DIALOG {app}, {menu}, {n}: done after {:.0?}, {:?}",
                clock::now().since(from),
                out.receipts
            );
            // Long enough for a late one, and for the engine to find a person who pauses.
            pause(3000);
            let out = engine.act(&call(), app, &json!([{"do": "press", "target": "escape"}]));
            println!("DIALOG {app}, {menu}, {n}: Escape {:?}", out.receipts);
            pause(300);
            let out = engine.act(&call(), app, &json!([{"do": "press", "target": "cmd+w"}]));
            println!("       cmd+w {:?}", out.receipts);
            pause(300);
        }
    }
    0
}
