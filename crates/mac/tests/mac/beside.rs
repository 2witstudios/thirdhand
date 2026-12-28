//! The person in another window of the same browser, while its window for files waits in the first one.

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
