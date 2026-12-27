//! An app that the hands start, and that comes forward by that.

use engine::guard::{Case, Guard, Verdict};
use engine::record::SETTLES;
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::Action;

use super::*;

const THERE: &str = "/Applications/Slow.app";

/// `Slow` comes forward 3.5 s after it was asked for, before macOS says that it has finished, as Chrome does, and once more
/// 1.5 s later. It can't do that itself: macOS refuses an app that was started behind the others (run 52157249970).
pub(super) fn slow(form: &Form) {
    let (slow, asked) = started();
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
    over(slow);
}

/// macOS names the login window as the app in front when that has ended and no other came, as if the screen were locked.
pub(super) fn after_theirs_ended(form: &Form) {
    let theirs = i32::try_from(form.theirs).unwrap();
    let theirs = NSRunningApplication::runningApplicationWithProcessIdentifier(theirs).unwrap();
    assert!(theirs.terminate());
    form::wait("their app to be gone", || (!shows(form.theirs) && theirs.isTerminated()).then_some(()));
    println!("       in front: {}, by the record {:?}", form::in_front(), front::now().app);
    over(started().0);
}

/// Has the hands start `Slow`, and gives its process and when it was asked for.
fn started() -> (u32, Moment) {
    let mac = Mac::default();
    let from = folder().join("Slow.app");
    assert!(
        Command::new("cp").arg("-R").args([from.as_path(), Path::new(THERE)]).status().unwrap().success()
    );
    let app = form::wait("Slow to be found", || mac.find("Slow").filter(|a| a.installed && !a.running));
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
    let answer = mac.act(permit, soon());
    println!("       started: {answer:?}");
    assert!(answer.is_ok());
    let slow = form::wait("Slow to run", || mac.find("Slow").filter(|a| a.running));
    (u32::try_from(slow.run).unwrap(), asked)
}

fn over(slow: u32) {
    signal("-KILL", slow);
    std::fs::remove_dir_all(THERE).unwrap();
}
