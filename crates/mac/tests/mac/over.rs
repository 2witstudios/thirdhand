//! Someone else's window over all of the screen while the browser's window for files is open.

use super::*;
use engine::COVERED;

/// It goes with this, also where a row panics.
struct Cover;

impl Drop for Cover {
    fn drop(&mut self) {
        let _ = Command::new("pkill").args(["-KILL", "-x", "Cover"]).status();
    }
}

pub(super) fn build(apps: &Path) {
    let cover = apps.join("cover");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cover.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&cover).status();
    assert!(built.unwrap().success());
    form::bundle(apps, &cover, "Cover");
}

/// Whether the cover lies before every window of the browser.
fn lies_over(t: &Try) -> bool {
    let runs = Command::new("pgrep").args(["-x", "Cover"]).output().unwrap().stdout;
    let cover = String::from_utf8_lossy(&runs).lines().next().and_then(|pid| pid.parse::<u32>().ok());
    let browser = t.mac.find(t.browser).unwrap().run;
    let all = form::lying();
    let at = |pid: u32| all.iter().position(|w| w.1 == pid);
    let browser = at(u32::try_from(browser).unwrap());
    cover.and_then(at).zip(browser).is_some_and(|(cover, browser)| cover < browser)
}

/// The page isn't drawn then, and the button that opens is asked about all the same: for the website that asked, with the whole path.
pub(super) fn covered(t: &mut Try, file: &Path) {
    *t.wants.lock().unwrap() = "";
    // A letter that they pressed before, as in the last row, would leave it untold which website asks.
    std::thread::park_timeout(Duration::from_secs(21));
    let (open, _) = t.opens();
    t.row("proof.txt");
    let page = t.until("the window for files", |v| v.file_windows.first().map(|w| w.page.clone()));
    t.check("it is known which page asks, before the cover comes", page.is_some(), &page);
    let cover = Cover;
    let mut app = Command::new("open");
    app.arg(t.theirs_at.with_file_name("Cover.app"))
        .arg("--args")
        .arg(t.theirs_at.with_file_name("cover.pid"));
    assert!(app.status().unwrap().success());
    form::wait("the cover over the browser", || lies_over(t).then_some(()));
    // It comes forward again within 0.3 s, and a page counts as covered only after a while.
    std::thread::park_timeout(Duration::from_secs(4));
    let _ = Command::new("open").arg(&t.theirs_at).status();
    std::thread::park_timeout(Duration::from_millis(800));
    let call = Call { caller: t.caller.clone(), person: &t.person, cancelled: &|| false };
    let says = t.engine.look(&call, Some(t.browser), None, None).text.contains(COVERED);
    let over = lies_over(t);
    println!("       the look says that it is covered: {says}");
    t.check("the browser is covered", over, &form::lying());
    t.hands_over(&open, "covered", file);
    // Safari's button can need the front, which brings it before the cover.
    println!("       the cover is still over it: {}", lies_over(t));
    drop(cover);
    t.cancels();
}
