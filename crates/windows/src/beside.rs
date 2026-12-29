//! The person may come to another window of the app while a step waits in it, as when it is busy. Once it hears of the step,
//! the window worked in can come forward over theirs and take what they type. Then theirs comes back. Test:
//! `app/windows/suite/late.py`.

use std::sync::Mutex;

use engine::hands::{Moment, What};

use crate::{choice, claim, clock, desk, drawn, ears, focus, front, held, lock, quirks};

struct Beside {
    app: u32,
    /// The window that is worked in.
    worked_in: isize,
    /// The window in front last, and since when.
    last: (isize, u64),
    /// Their own window in this app, since when they are there, and whether they were choosing another since.
    theirs: Option<(isize, u64, bool)>,
    until: Moment,
}

static BESIDE: Mutex<Option<Beside>> = Mutex::new(None);

/// Something is about to be done from behind: in the window worked in last, or in the app's first if that is gone.
pub(crate) fn watch(last: isize, first: isize) {
    let worked_in = Some(focus::window_of(last)).filter(|w| desk::shown(*w)).unwrap_or(first);
    let until = clock::now() + quirks::LATE;
    let app = desk::app_of(worked_in);
    held::no_more(app);
    *lock(&BESIDE) = Some(Beside { app, worked_in, last: (0, 0), theirs: None, until });
    if let Some(window) = desk::front() {
        came(window);
    }
}

/// This window is in front.
pub(crate) fn came(window: isize) {
    let mut beside = lock(&BESIDE);
    let Some(b) = beside.as_mut().filter(|b| b.last.0 != window && clock::now() < b.until) else { return };
    b.last = (window, ears::tick());
    if desk::app_of(window) != b.app {
        // On the way to another window, a list or the taskbar is there.
        b.theirs = b.theirs.filter(|_| desk::is_launcher(window)).map(|(w, since, _)| (w, since, true));
    } else if !focus::is_over(window, b.worked_in) {
        b.theirs = Some((window, b.last.1, false));
    } else if let Some((theirs, since, false)) = b.theirs {
        let app = b.app;
        drop(std::thread::spawn(move || back(app, window, theirs, since)));
    }
}

fn back(app: u32, window: isize, theirs: isize, since: u64) {
    // Windows can report it before it is so.
    ears::until(app, quirks::FRONT, || desk::front() == Some(window));
    let called = || {
        // What brought them to their own window is heard a little later.
        let after = since + quirks::HEARD.as_millis() as u64;
        // A click in a window that is switched off brings up what is open over it.
        let there =
            |last| last == window || !desk::usable(last) && claim::number(last) == claim::number(window);
        choice::clicked_window().map_or_else(|| ears::switched_since(after), there)
    };
    let last = ears::last_input();
    // They may have done something just now that isn't heard yet.
    let missed = || ears::until(app, quirks::HEARD, || called() || !ears::unheard(last)) && called();
    if called() || ears::unheard(last) && missed() {
        // They went there themselves. What opens there next is no reason to send them to the other one.
        if let Some(b) =
            lock(&BESIDE).as_mut().filter(|b| b.theirs.is_some_and(|t| (t.0, t.1) == (theirs, since)))
        {
            b.theirs = None;
        }
        return;
    }
    clock::trace(&format!("beside: window {window} came over theirs {theirs} by itself"));
    // One that they minimised stays so. And while the front is lent, the app's windows are the agent's to order.
    let still = || front::known().theirs == Some(app.into()) && !drawn::folded(theirs);
    if desk::front() == Some(window) && desk::shown(theirs) && still() {
        clock::trace("the front: the window worked in came over theirs, and theirs is put back");
        front::ask_for(theirs);
        if ears::touched_since(since) {
            ears::tell(app, What::KeyWent, clock::now());
        }
    }
}
