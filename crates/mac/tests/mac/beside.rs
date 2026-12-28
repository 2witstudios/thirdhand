//! The person in another window of the same browser, while its window for files waits in the first one, and a window that
//! shows files as they set it.

use super::*;

/// Safari's button can stay disabled until it is in front, and no front can be lent where the person is already. Then
/// it is theirs to press, and nobody is asked for nothing. If it works from behind all the same, that is fine too.
pub(super) fn another_window(t: &mut Try, file: &Path) {
    *t.wants.lock().unwrap() = "";
    std::thread::park_timeout(Duration::from_secs(3));
    let (open, view) = t.opens();
    t.row("proof.txt");
    t.act(true, &json!({"do": "menu", "target": "File > New Window"}));
    // What was done to it before can bring it forward for 3 s, and that would be our doing.
    std::thread::park_timeout(Duration::from_secs(4));
    let _ = Command::new("open").args(["-a", t.browser]).status();
    std::thread::park_timeout(Duration::from_secs(2));
    let there = form::in_front();
    let (out, asked) = t.act(true, &json!({"do": "click", "target": open}));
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
    let right =
        files.is_none() && came.is_empty() && out.text.contains("macOS doesn't tell which file an icon is");
    t.check(&format!("no file by a picture, {view}"), right, &(files, came, asked, &out.text));
    t.cancels();
}
