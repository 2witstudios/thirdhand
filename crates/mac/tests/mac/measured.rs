//! Trial only: whether the browser can be read with a file selected in its window for files, before the mend and after, in each view.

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

pub(super) fn each_view(t: &mut Try) {
    for number in ["1", "2", "3"] {
        shows(number);
        let (_, view) = t.opens();
        let say = |what: &str, is: String| println!("       MEASURED {}, {view}, {what}: {is}", t.browser);
        say("nothing done yet, mended", reads(t));
        // P, for proof.txt.
        presses(t, 35);
        say("the person selected a file, mended", reads(t));
        clock::OLD.store(true, Ordering::Relaxed);
        say("the same, as before the mend", reads(t));
        // How long it lasts, in the view where it was seen.
        if number == "1" {
            say("the same once more", reads_for(t, 25));
        }
        // Escape.
        presses(t, 53);
        say("the window closed, as before the mend", reads(t));
        clock::OLD.store(false, Ordering::Relaxed);
        say("the window closed, mended", reads(t));
        t.cancels();
        // Whether the browser still does what the person wants while it can't be read: they select the file and give it.
        t.opens();
        t.came();
        presses(t, 35);
        clock::OLD.store(true, Ordering::Relaxed);
        say("selected once more, as before the mend", reads(t));
        // Return.
        presses(t, 36);
        say("the person pressed Return, and the page got", format!("{:?}", t.came()));
        say("after that, as before the mend", reads(t));
        clock::OLD.store(false, Ordering::Relaxed);
        say("after that, mended", reads(t));
        t.cancels();
    }
}

/// Where the page of the browser's window for printing stands, which the person opens.
pub(super) fn printing(t: &mut Try) {
    holds(t, 35, CGEventFlags::MaskCommand);
    std::thread::park_timeout(Duration::from_secs(4));
    for old in [false, true] {
        clock::OLD.store(old, Ordering::Relaxed);
        println!("       MEASURED {}, printing, as before the mend {old}: {}", t.browser, reads(t));
        let app = t.mac.find(t.browser).unwrap();
        let Ok(v) = t.mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) else { continue };
        for c in v.controls.iter().filter(|c| c.role == Role::Dialog || c.depth == 0 || c.role.acts()) {
            println!("       | {}{}, in a page {}", " ".repeat(c.depth.into()), c.line(), c.in_page());
        }
    }
    clock::OLD.store(false, Ordering::Relaxed);
    presses(t, 53);
    println!("       MEASURED {}, printing closed: {}", t.browser, reads(t));
}
