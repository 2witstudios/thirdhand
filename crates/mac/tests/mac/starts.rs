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
        comes_and_goes_back(slow.run, form.theirs);
        back = Some(clock::now());
        stays(form.theirs);
    }
    // Chrome came once more after that, and it was heard of 0.78 s after it had finished (run 52172861270).
    let up = finished(slow.run);
    std::thread::park_timeout(clock::left(up + Duration::from_millis(770)));
    println!("       brought {:?} after it had finished", clock::now().since(up));
    comes_and_goes_back(slow.run, form.theirs);
    (0..3).for_each(|_| stays(form.theirs));
    assert_eq!(front::now().theirs, Some(form.theirs.into()));
}

/// They click in its window, which is new and has never been in front, but was there for them to see.
pub(super) fn they_click(form: &Form) {
    let (slow, up) = up_behind(form);
    let shown = its_window(&slow, up);
    // The hands look every 0.1 s.
    std::thread::park_timeout(clock::left(shown + Duration::from_millis(550)));
    click(in_its_window());
    is_theirs(&slow, up);
}

/// How soon after its window came a click has to follow, to say anything: a window counts from 0.4 s on, and the hands look
/// every 0.1 s.
const AT_ONCE: Duration = Duration::from_millis(250);

/// Its window comes up under their pointer just as they click. They meant what was there before, and go on typing.
/// A round whose click came late says nothing of the hands, and only that lets it be done again.
pub(super) fn it_comes_under_a_click(form: &Form) {
    let mut late = Vec::new();
    loop {
        let (slow, _) = started();
        let (run, theirs) = (slow.run, form.theirs);
        // It does nothing else, so that the click comes soon.
        let (shown, after) = std::thread::spawn(move || clicks_as_it_comes(run, theirs)).join().unwrap();
        println!("       clicked at most {after:?} after its window came, {} rounds were late", late.len());
        if after <= AT_ONCE {
            return goes_back_under_it(form, shown);
        }
        late.push(after);
        assert!(late.len() < 5, "the stage was slow and nothing was judged: clicked after {late:?}");
        drop(slow);
        form::wait("it to be gone", || (!form::lying().iter().any(|w| w.1 == run)).then_some(()));
        // That click may have put it in front.
        assert!(quirks::bring_without_windows(theirs.into()));
        form::wait("their app in front", || shows(theirs).then_some(()));
    }
}

/// Clicks as soon as its window is there. Says when that was seen, and how long after it the click came at most.
fn clicks_as_it_comes(run: u32, theirs: u32) -> (Moment, Duration) {
    post(CGEventType::MouseMoved, in_its_window());
    let end = clock::now() + Duration::from_secs(20);
    let mut without = clock::now();
    loop {
        let from = clock::now();
        if form::lying().iter().any(|w| w.1 == run) {
            break;
        }
        assert!(from < end, "its window never came");
        without = from;
        std::thread::park_timeout(Duration::from_millis(1));
    }
    let shown = clock::now();
    assert!(shows(theirs), "in front before the click: {:?}", front::now());
    post(CGEventType::LeftMouseDown, in_its_window());
    let after = clock::now().since(without);
    post(CGEventType::LeftMouseUp, in_its_window());
    (shown, after)
}

/// Theirs is back after that click, stays, and gets the next key.
fn goes_back_under_it(form: &Form, shown: Moment) {
    let back = || Some(front::now()).filter(|f| f.app == Some(form.theirs.into()) && f.since > shown);
    let back = form::wait("their app to be back", back);
    println!(
        "       it came by the click, and theirs was back {:?} after the window",
        back.since.since(shown)
    );
    (0..4).for_each(|_| stays(form.theirs));
    assert_eq!(front::now().theirs, Some(form.theirs.into()));
    // The letter A, as from the hardware.
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
    form::wait("their letter", || form.told_by(1).iter().any(|t| t == "a letter").then_some(()));
}

/// Waits until its window is on the screen.
fn its_window(slow: &Slow, up: Moment) -> Moment {
    form::wait("its window", || form::lying().iter().any(|w| w.1 == slow.run).then_some(()));
    let shown = clock::now();
    println!("       its window was there {:?} after it had finished", shown.since(up));
    shown
}

fn in_its_window() -> CGPoint {
    CGPoint::new(940.0, CGDisplayBounds(CGMainDisplayID()).size.height - 200.0)
}

/// They switch to it with Command-Tab. It came by itself just before and went back, so it is the next in the switcher.
pub(super) fn they_switch(form: &Form) {
    let (slow, up) = up_behind(form);
    comes_and_goes_back(slow.run, form.theirs);
    std::thread::park_timeout(clock::left(up + Duration::from_millis(400)));
    command_tab();
    is_theirs(&slow, up);
}

/// Has the hands start it, and waits until it has finished.
fn up_behind(form: &Form) -> (Slow, Moment) {
    let (slow, _) = started();
    let up = finished(slow.run);
    assert!(shows(form.theirs));
    (slow, up)
}

/// It came while that still counts as our doing, and stays: they chose it.
fn is_theirs(slow: &Slow, up: Moment) {
    form::wait("it in front", || shows(slow.run).then_some(()));
    let came = front::now().since.since(up);
    println!("       they called it, and it came {came:?} after it had finished");
    assert!(came < Duration::from_millis(1400), "too late to say anything");
    (0..4).for_each(|_| stays(slow.run));
    assert_eq!(front::now().theirs, Some(slow.run.into()));
}

/// Waits until macOS says that it has finished starting.
fn finished(slow: u32) -> Moment {
    let app =
        NSRunningApplication::runningApplicationWithProcessIdentifier(slow.try_into().unwrap()).unwrap();
    form::wait("it to finish starting", || app.isFinishedLaunching().then(clock::now))
}

/// macOS names the login window as the app in front when that has ended and no other came, as if the screen were locked.
pub(super) fn after_theirs_ended(form: &Form) {
    let theirs = i32::try_from(form.theirs).unwrap();
    let theirs = NSRunningApplication::runningApplicationWithProcessIdentifier(theirs).unwrap();
    assert!(theirs.terminate());
    form::wait("their app to be gone", || (!shows(form.theirs) && theirs.isTerminated()).then_some(()));
    let named = form::in_front();
    // macOS 26 puts another app in front.
    let shown = if named.contains("loginwindow") { "" } else { ", so the login window is not shown here" };
    println!("       in front: {named}, by the record {:?}{shown}", front::now().app);
    drop(started());
}

/// `Slow`, installed for one test and gone after it, also if that fails.
struct Slow {
    run: u32,
}

impl Drop for Slow {
    fn drop(&mut self) {
        let _ = Command::new("kill").args(["-KILL", &self.run.to_string()]).status();
        let _ = std::fs::remove_dir_all(THERE);
    }
}

/// Has the hands start it, and says when it was asked for.
fn started() -> (Slow, Moment) {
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
    (Slow { run: u32::try_from(slow.run).unwrap() }, asked)
}
