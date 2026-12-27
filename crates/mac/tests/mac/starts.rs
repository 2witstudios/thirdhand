//! An app that the hands start, and that comes forward by that.

use engine::guard::{Case, Guard, Verdict};
use engine::record::SETTLES;
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::Action;

use super::*;

/// `Slow` comes forward 3.5 s after it was asked for, before macOS says that it has finished, as Chrome does, and once more
/// 1.5 s later. It can't do that itself: macOS refuses an app that was started behind the others (run 52157249970).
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
    let slow = form::wait("Slow to run", || mac.find("Slow").filter(|a| a.running));
    let slow = u32::try_from(slow.run).unwrap();
    let mut back = None;
    for after in [3500, 5000] {
        std::thread::park_timeout(clock::left(asked + Duration::from_millis(after)));
        println!("       brought after {:?}", clock::now().since(asked));
        // Sooner than that, it would be ours still from the first time.
        assert!(back.is_none_or(|at| clock::now().since(at) > SETTLES), "the second time says nothing");
        comes_and_goes_back(slow, form.theirs);
        back = Some(clock::now());
        stays(form.theirs);
    }
    std::thread::park_timeout(clock::left(asked + Duration::from_secs(9)));
    // It has finished by then, and may come once more.
    stays(form.theirs);
    stays(form.theirs);
    assert_eq!(front::now().theirs, Some(form.theirs.into()));
    signal("-KILL", slow);
    std::fs::remove_dir_all(there).unwrap();
}
