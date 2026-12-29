//! Trial only: whether the browser can be read with a file selected in its window for files, before the mend and after.

use super::beside::{press, shows};
use super::*;
use objc2_core_graphics::CGEventFlags;

/// After how long a read gets through, and what is selected in the window for files if one is there.
fn reads(t: &Try) -> String {
    reads_for(t, 8)
}

fn reads_for(t: &Try, seconds: u64) -> String {
    let from = clock::now();
    while clock::now().since(from) < Duration::from_secs(seconds) {
        let app = t.mac.find(t.browser).unwrap();
        if let Ok(v) = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) {
            let files = v.file_windows.first().map(|w| w.files.clone());
            return format!("read after {:?}, window for files: {files:?}", clock::now().since(from));
        }
        std::thread::park_timeout(Duration::from_millis(50));
    }
    format!("CAN'T BE READ within {seconds} s")
}

/// The person presses this in the browser, and goes back to their own app.
fn presses(t: &Try, key: u16) {
    holds(t, key, CGEventFlags::empty());
}

fn holds(t: &Try, key: u16, held: CGEventFlags) {
    let _ = Command::new("open").args(["-a", t.browser]).status();
    std::thread::park_timeout(Duration::from_millis(1500));
    press(key, held);
    std::thread::park_timeout(Duration::from_millis(1500));
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(Duration::from_millis(800));
}

pub(super) fn columns(t: &mut Try) {
    shows("1");
    let (_, view) = t.opens();
    let say = |what: &str, is: String| println!("       MEASURED {}, {view}, {what}: {is}", t.browser);
    say("nothing done yet, mended", reads(t));
    // P, for proof.txt.
    presses(t, 35);
    let mended = reads(t);
    clock::OLD.store(true, Ordering::Relaxed);
    let before = reads(t);
    clock::OLD.store(false, Ordering::Relaxed);
    let again = reads(t);
    say("a file selected, mended", mended.clone());
    say("a file selected, as before the mend", before);
    say("a file selected, mended once more", again.clone());
    // Escape.
    presses(t, 53);
    say("the window closed, mended", reads(t));
    t.check(
        "read with a file selected in columns",
        mended.starts_with("read") && again.starts_with("read"),
        &0,
    );
    t.cancels();
}
