//! A trial: an app is started and lent the front again and again. Whether each answered before that, and what one that didn't was
//! doing. The same file runs with main's hands and with those of #146.

use std::ptr::{NonNull, null};

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFString, CFType};

use super::*;

/// What Accessibility says when it is asked this of the app, and the answer. 0 is yes, -25211 is no.
fn asked(run: u32, name: &'static str) -> (i32, *const CFType) {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(run as i32) };
    asked_of(&app, name)
}

fn asked_of(el: &AXUIElement, name: &'static str) -> (i32, *const CFType) {
    let mut out: *const CFType = null();
    // SAFETY: `out` is ours to write to. What it is given is never let go of, which a trial can afford.
    let said = unsafe { el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out)) };
    (said.0, out)
}

/// What a start is followed by.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    Lent,
    /// It is only asked, and never lent the front.
    OnlyAsked,
}

fn say(program: &str, args: &[&str]) {
    let out = Command::new("perl").args(["-e", "alarm 20; exec @ARGV", program]).args(args).output().unwrap();
    println!("--- {program} {args:?}");
    println!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

/// Whether the app answers, has finished starting, and what its process does.
fn state(run: u32) -> (i32, bool, String) {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(run as i32);
    let ps = Command::new("ps").args(["-o", "stat=,time=", "-p", &run.to_string()]).output().unwrap();
    let ps = String::from_utf8_lossy(&ps.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    (asked(run, "AXWindows").0, app.is_some_and(|a| a.isFinishedLaunching()), ps)
}

/// The middle of the first folder in the Dock.
fn folder_in_the_dock() -> CGPoint {
    let dock = Command::new("pgrep").args(["-x", "Dock"]).output().unwrap();
    let dock: u32 = String::from_utf8_lossy(&dock.stdout).trim().parse().unwrap();
    let inside = |(said, out): (i32, *const CFType)| {
        assert_eq!(said, 0);
        // SAFETY: Accessibility gives a list of elements for this, and it is never let go of.
        unsafe { &*out.cast::<CFArray<AXUIElement>>() }.iter().collect::<Vec<_>>()
    };
    let items = inside(asked_of(&inside(asked(dock, "AXChildren"))[0], "AXChildren"));
    let is = |el: &AXUIElement| {
        let (said, out) = asked_of(el, "AXSubrole");
        // SAFETY: as above, and it is text.
        said == 0
            && unsafe { &*out }
                .downcast_ref::<CFString>()
                .is_some_and(|s| s.to_string() == "AXFolderDockItem")
    };
    let item = items.iter().find(|i| is(i)).expect("a folder in the Dock");
    let mut at = [CGPoint::default(); 2];
    for (name, at) in ["AXPosition", "AXSize"].into_iter().zip(&mut at) {
        let (said, out) = asked_of(item, name);
        assert_eq!(said, 0);
        let kind = if name == "AXSize" {
            objc2_application_services::AXValueType::CGSize
        } else {
            objc2_application_services::AXValueType::CGPoint
        };
        // SAFETY: each is a value of that kind, and both are two numbers.
        assert!(unsafe {
            (*out.cast::<objc2_application_services::AXValue>()).value(kind, NonNull::from(at).cast())
        });
    }
    CGPoint::new(at[0].x + at[1].x / 2.0, at[0].y + at[1].y / 2.0)
}

pub(super) fn again_and_again(form: &Form) {
    let said = |name: &str| std::env::var(name).unwrap();
    let (hands, starts) = (said("THIRDHAND_HANDS"), said("THIRDHAND_STARTS").parse::<usize>().unwrap());
    let from = clock::now();
    let mut counts = [(Then::Lent, 0, 0, 0), (Then::OnlyAsked, 0, 0, 0)];
    for n in 1..=starts {
        // Each block ends in time, however much there was to look at.
        if clock::now().since(from) > Duration::from_secs(180) {
            break;
        }
        if form::front() != Some(form.theirs) {
            assert!(quirks::bring_without_windows(form.theirs.into()));
            form::wait("their app in front", || shows(form.theirs).then_some(()));
        }
        let then = if n % 3 == 0 { Then::OnlyAsked } else { Then::Lent };
        // What came before the one that was seen.
        let folder_first = n % 4 == 0;
        if folder_first {
            click(folder_in_the_dock());
            std::thread::park_timeout(Duration::from_millis(1000));
        }
        let book = folder().join(format!("comes{n}.txt"));
        let mut open = Command::new("open");
        open.args(["-n", "-g"]).arg(folder().join("Slow.app")).arg("--args").arg(&book);
        assert!(open.status().unwrap().success());
        let pid = book.with_extension("txt.pid");
        let run: u32 = form::wait("another app", || std::fs::read_to_string(&pid).ok()?.parse().ok());
        std::thread::park_timeout(Duration::from_millis(1100));
        let before = state(run);
        let dumb = before.0 != 0;
        let asked = clock::now();
        let came = then == Then::OnlyAsked || {
            front::prepare(run.into());
            front::lend(run.into(), TICKET, soon())
        };
        let took = clock::now().since(asked);
        println!(
            "START {hands} {n} {then:?}, folder first {folder_first}, process {run}: before {before:?}, came {came} after {took:?}"
        );
        let count = &mut counts[usize::from(then == Then::OnlyAsked)];
        *count = (then, count.1 + 1, count.2 + usize::from(dumb), count.3 + usize::from(!came));
        if !came || dumb {
            println!(
                "MISSED {hands} {n}, process {run}: now {:?}, front {}, windows {:?}",
                state(run),
                form::in_front(),
                form::lying()
            );
            let one = run.to_string();
            say("sample", &[&one, "1", "-mayDie"]);
            say("lsappinfo", &["info", "-app", &one]);
            let about = format!("processID == {run} OR eventMessage CONTAINS \"{run}\"");
            say("log", &["show", "--last", "15s", "--style", "compact", "--predicate", &about]);
            if then == Then::Lent {
                front::give_back();
                std::thread::park_timeout(Duration::from_secs(3));
                let now = state(run);
                front::prepare(run.into());
                println!("AGAIN {hands} {n}: {now:?}, came {}", front::lend(run.into(), TICKET, soon()));
            }
        }
        front::give_back();
        signal("-KILL", run);
        std::thread::park_timeout(Duration::from_millis(300));
    }
    for (then, of, dumb, missed) in counts {
        println!("COUNT {hands} {then:?}: of {of}, dumb before {dumb}, didn't come {missed}");
    }
}
