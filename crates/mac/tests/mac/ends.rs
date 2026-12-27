//! The app that was lent the front ends, and the person's comes back.

use super::*;

/// At once, as in a crash.
pub(super) fn killed(form: &Form) {
    goes(form, |form| signal("-KILL", form.run));
}

/// As by its menu. Its process stays 0.3 s longer, so AppKit can have lost it while it is still there.
pub(super) fn quits(form: &Form) {
    goes(form, |form| {
        let run = i32::try_from(form.run).unwrap();
        assert!(NSRunningApplication::runningApplicationWithProcessIdentifier(run).unwrap().terminate());
    });
}

/// Whether there is a process with this number.
fn there(pid: i32) -> bool {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    // SAFETY: signal 0 is sent to nobody; it only says whether it could be.
    unsafe { kill(pid, 0) == 0 }
}

fn goes(form: &Form, end: impl Fn(&Form)) {
    assert!(lend(form));
    let run = i32::try_from(form.run).unwrap();
    let (from, mut app, mut lost, mut gone) = (clock::now(), front::now().app, None, None);
    end(form);
    form::wait("the process to end", || {
        let now = clock::now().since(from);
        let has = NSRunningApplication::runningApplicationWithProcessIdentifier(run);
        if lost.is_none() && has.is_none_or(|a| a.isTerminated()) {
            lost = Some(now);
        }
        if gone.is_none() && !there(run) {
            gone = Some(now);
        }
        let front = front::now().app;
        if front != app {
            println!("       in front after {now:.0?}: {front:?}, theirs is {}", form.theirs);
            app = front;
        }
        (lost.is_some() && gone.is_some()).then_some(())
    });
    println!(
        "       AppKit lost it after {:.0?}, its process ended after {:.0?}",
        lost.unwrap(),
        gone.unwrap()
    );
    // macOS 15 puts the login window there and macOS 26 another app, until the person's is asked for.
    let theirs = Some(form.theirs.into());
    form::wait("the person's app in front", || (form::front() == Some(form.theirs)).then_some(()));
    form::wait("the record to show it", || {
        let says = front::now();
        (says.app == theirs && says.theirs == theirs).then_some(())
    });
    stays(form.theirs);
}
