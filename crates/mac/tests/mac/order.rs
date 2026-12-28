//! The order of the windows on a real desktop.

use super::*;
use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use form::lying;
use hands::Action;
use objc2_app_kit::NSApplicationActivationOptions;

type Lying = Vec<(u32, u32)>;

/// Someone has two windows, and Finder one over the second or under it. All three are over the form. Finder may have more of them, left by
/// other tests: those can lie under the form, as it doesn't always bring them all.
fn four(form: &Form) -> (Lying, u32) {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    assert!(quirks::bring_without_windows(form.theirs.into()));
    form::wait("the other app in front", || shows(form.theirs).then_some(()));
    signal("-USR1", form.theirs);
    let from = clock::now();
    let all = form::wait("four windows", || {
        let all = lying();
        let over: Vec<_> = all.iter().take_while(|w| w.1 != form.run).collect();
        let of = |pid| over.iter().filter(|w| w.1 == pid).count();
        if clock::now().since(from) > Duration::from_secs(9) {
            println!("       {all:?}, theirs {}, Finder {finder}, the form {}", form.theirs, form.run);
        }
        let ready = all[0].1 == form.theirs && of(form.theirs) == 2 && of(finder) > 0;
        (ready && over.len() < all.len()).then_some(all)
    });
    (all, finder)
}

pub(super) fn back(form: &Form) {
    let (before, _) = four(form);
    // Finder may open another one meanwhile.
    let order = || lying().into_iter().filter(|w| before.contains(w)).collect::<Vec<_>>();
    for _ in 0..5 {
        assert!(lend(form));
        give_back(form.theirs);
        let mut last = before.clone();
        timed("windows as they were", || {
            form::wait("the old order", || {
                let now = order();
                if now != last {
                    println!("       {now:?}, before {before:?}");
                    last.clone_from(&now);
                }
                (now == before).then_some(())
            })
        });
        // The next lending is another one only once this is over.
        std::thread::park_timeout(Duration::from_millis(250));
        assert_eq!(order(), before, "and it lasts");
    }
    let told = form.told_by(1);
    assert!(!told.iter().any(|t| t == "keys to Second"), "{told:?}");
    stays(form.theirs);
}

/// Holds Command down, or lets go of it.
fn command(down: bool) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = CGEvent::new_keyboard_event(source.as_deref(), 55, down).unwrap();
    CGEvent::set_flags(Some(&event), if down { CGEventFlags::MaskCommand } else { CGEventFlags::empty() });
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    std::thread::park_timeout(Duration::from_millis(50));
}

pub(super) fn bring(pid: u32, how: NSApplicationActivationOptions) {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32).unwrap();
    app.activateWithOptions(how);
}

/// A person who holds a key isn't still, so the form isn't lent the front. Then they bring Finder's window forward, and
/// their own window again. The next lending puts back what they made of it, and not what was there before.
pub(super) fn called_off(form: &Form) {
    let (_, finder) = four(form);
    let mac = Mac::default();
    let app = mac.find(&form.run.to_string()).unwrap();
    let view = mac.read(&app, Scope::Whole, soon()).unwrap();
    let first = |all: &Lying, pid| all.iter().position(|w| w.1 == pid);
    let last = |all: &Lying, pid| all.iter().rposition(|w| w.1 == pid);
    // Both of theirs over Finder's.
    bring(form.theirs, NSApplicationActivationOptions::ActivateAllWindows);
    form::wait("both of theirs on top", || {
        let all = lying();
        (last(&all, form.theirs) < first(&all, finder)).then_some(())
    });
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let case = Case {
        app,
        action: Action::Front,
        view: &view,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    command(true);
    let done = mac.act(permit, soon());
    command(false);
    assert!(matches!(done, Err(Trouble::Changed)), "{done:?}");
    for pid in [finder, form.theirs] {
        // Its top window comes with it.
        bring(pid, NSApplicationActivationOptions::empty());
        form::wait("it to be in front", || shows(pid).then_some(()));
    }
    let theirs = form::wait("Finder's between theirs", || {
        let all = lying();
        (first(&all, finder) < last(&all, form.theirs) && all[0].1 == form.theirs).then_some(all)
    });
    assert!(lend(form));
    give_back(form.theirs);
    // By then the windows are put back.
    std::thread::park_timeout(Duration::from_secs(1));
    assert_eq!(lying(), theirs, "each is a window and whose it is");
}

/// A program that is over with its test.
struct Running(std::process::Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill().and_then(|()| self.0.wait());
    }
}

/// Among theirs lies the window of a program that takes no question by Accessibility. All the others are put back, and it isn't
/// waited for: not after each of them, and not once more in the end. Then they go on in the app meanwhile, and are lent from again.
pub(super) fn one_that_nobody_raises(form: &Form) {
    let running = Running(Command::new(folder().join("form")).args(["none", "mute"]).spawn().unwrap());
    let mute = running.0.id();
    form::wait("its window", || lying().iter().any(|w| w.1 == mute).then_some(()));
    four(form);
    let others = || lying().into_iter().filter(|w| w.1 != mute).collect::<Vec<_>>();
    let before = others();
    let at = |all: &Lying| all.iter().position(|w| w.1 == mute);
    assert!(
        at(&lying()) < lying().iter().position(|w| w.1 == form.run),
        "it lies over the form: {:?}",
        lying()
    );
    for _ in 0..5 {
        assert!(lend(form));
        give_back(form.theirs);
        let took = timed("the others as they were", || {
            form::wait("the old order", || (others() == before).then_some(()));
        });
        assert!(took < Duration::from_millis(500), "it was waited for: {took:?}");
        // No time to settle: the next lending must not take a half-made order for theirs.
        std::thread::park_timeout(Duration::from_millis(20));
    }
    std::thread::park_timeout(Duration::from_millis(2500));
    assert_eq!(others(), before, "and it lasts");
    println!("       it lies at {:?} of {:?}", at(&lying()), lying());
}
