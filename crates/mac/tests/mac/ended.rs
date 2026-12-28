//! Real apps that a test ends itself.

use super::form::{front, run, wait};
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
    if front().is_none() {
        finder();
    }
}

pub(crate) fn finder() {
    run(Command::new("open").args(["-a", "Finder"]));
    let finder = run(Command::new("pgrep").args(["-x", "Finder"]));
    wait("the Finder in front", || (front().map(|f| f.to_string()) == Some(finder.clone())).then_some(()));
}

/// Whether the system knows it as one that has started.
pub(crate) fn up(name: &str) -> Option<()> {
    let known = run(Command::new("lsappinfo").args(["find", &format!("LSDisplayName={name}")]));
    (!known.is_empty()).then_some(())
}
