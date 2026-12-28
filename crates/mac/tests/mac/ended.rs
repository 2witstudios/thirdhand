//! Real apps that a test ends itself.

use super::form::{front, in_front, run, wait};
use super::*;

/// Ends every app of this name, and waits until the system has it gone too: one that is opened sooner is error -600 (run 52267795740).
/// Then something is in front again. Without that nothing of ours opens an app, since it couldn't be given back.
pub(crate) fn ended(name: &str) {
    let _ = Command::new("pkill").args(["-x", name]).status();
    wait("it to be gone", || {
        let runs = Command::new("pgrep").args(["-x", name]).output().unwrap().status.success();
        let known = run(Command::new("lsappinfo").args(["find", &format!("LSDisplayName={name}")]));
        (!runs && known.is_empty()).then_some(())
    });
    somebody();
}

/// On macOS 15 the login window counts as in front when nobody else is, and nothing of ours can give the front back to that.
pub(crate) fn somebody() {
    if front().is_none() || in_front().contains("\"loginwindow\"") {
        finder();
    }
}

pub(crate) fn finder() {
    // Asked as a click in the Dock does, it opens a window, which lay over the browser's (run 52284802960).
    let finder: u32 = run(Command::new("pgrep").args(["-x", "Finder"])).parse().unwrap();
    let mut asked = 0;
    wait("the Finder in front", || {
        if asked % 40 == 0 {
            assert!(mac_hands::quirks::bring_without_windows(finder.into()));
        }
        asked += 1;
        (front() == Some(finder)).then_some(())
    });
}

/// Whether the system knows it as one that has started.
pub(crate) fn up(name: &str) -> Option<()> {
    let known = run(Command::new("lsappinfo").args(["find", &format!("LSDisplayName={name}")]));
    (!known.is_empty()).then_some(())
}
