//! An app that the hands start, and that comes forward by that.

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::Action;

use super::*;

/// `Slow` comes forward 3.5 s after it was asked for, before macOS says that it has finished, as Chrome does.
pub(super) fn slow(form: &Form) {
    let there = Path::new("/Applications/Slow.app");
    let from = folder().join("Slow.app");
    assert!(Command::new("cp").arg("-R").args([from.as_path(), there]).status().unwrap().success());
    let mac = Mac::default();
    let app = form::wait("Slow to be found", || mac.find("Slow"));
    assert!(app.installed && !app.running, "{app:?}");
    let (table, view) = (Table::new(Caller::at(Level::Full), Vec::new()), View::default());
    let case = Case {
        app,
        action: Action::Start(None),
        view: &view,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    let asked = clock::now();
    println!("       started: {:?}", mac.act(permit, soon()));
    let slow = form::wait("Slow in front", || form::front().filter(|f| *f != form.theirs));
    let came = clock::now().since(asked);
    form::wait("their app in front again", || shows(form.theirs).then_some(()));
    println!("       it came after {came:?}, and was back after {:?}", clock::now().since(asked));
    // It has finished by then, and may come once more.
    stays(form.theirs);
    stays(form.theirs);
    assert_eq!(front::now().theirs, Some(form.theirs.into()));
    signal("-KILL", slow);
    std::fs::remove_dir_all(there).unwrap();
    assert!(came > Duration::from_secs(3), "too quick to say anything");
}
