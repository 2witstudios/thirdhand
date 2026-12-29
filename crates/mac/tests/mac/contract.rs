//! The tests that every platform has to pass, on a real form in AppKit behind someone else's app. It opens windows
//! and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test contract -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use form::Form;
use hands::contract::{ALL, Stage, Test};
use hands::{Action, Chord, Control, Hands, LONGEST_CALL, Menu, Permit, Role, Scope, Trouble, View};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;

struct Desk {
    mac: Mac,
    form: Form,
}

impl Stage for Desk {
    fn hands(&self) -> &dyn Hands {
        &self.mac
    }

    fn told(&self) -> Vec<String> {
        self.form.told()
    }

    fn front(&self) -> Option<u64> {
        form::front().map(u64::from)
    }
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let how = std::env::var("LOOP").unwrap_or_default();
    if how == "alone" {
        // No hands in this process, and nothing that listens.
        opens_only();
        return;
    }
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(move || {
        if how == "listening" {
            opens_only();
            std::process::exit(0);
        }
        let done = catch_unwind(all).unwrap_or(false);
        std::process::exit(i32::from(!done));
    });
    front::turn(main);
}

/// For how long the engine lends the front at most.
const LEASE: Duration = Duration::from_millis(250);

/// What only works in front is done in one lease, though the menus were asked just before it, as the engine does.
fn saves_in_a_lease(s: &dyn Stage) -> Result<(), String> {
    let (h, soon) = (s.hands(), || clock::now() + LONGEST_CALL);
    let app = h.find("Contract").ok_or("the form isn't there")?;
    let view = h.read(&app, Scope::Whole, soon()).map_err(|e| format!("{e:?}"))?;
    let permit = |action| -> Result<Permit, String> {
        let table = Table::new(Caller::at(Level::Full), Vec::new());
        let case = Case {
            app: app.clone(),
            action,
            view: &view,
            marked: false,
            stood: false,
            gone: &[],
            now: clock::now(),
        };
        match Guard::default().judge(&table, case, None) {
            Verdict::Go(permit) => Ok(permit),
            no => Err(format!("{no:?}")),
        }
    };
    let save = || -> Result<Permit, String> {
        let keys = Chord::parse("cmd+s")?;
        let found = h.menu(&app, Menu::Keys(&keys), soon()).map_err(|e| format!("{e:?}"))?;
        permit(Action::Menu(found.into_iter().next().ok_or("no Save")?))
    };
    for n in 1..=3 {
        let asks = clock::now();
        loop {
            match h.act(save()?, soon()) {
                Err(Trouble::NeedsFront(_)) => break,
                Err(Trouble::Changed) => {}
                other => return Err(format!("from behind, {n}: {other:?}")),
            }
        }
        let mut again = save()?;
        println!("       asked for the front after {:?}", clock::now().since(asks));
        let from = clock::now();
        h.act(permit(Action::Front)?, soon()).map_err(|e| format!("front, {n}: {e:?}"))?;
        loop {
            match h.act(again, from + LEASE) {
                Ok(_) => break,
                Err(Trouble::NeedsFront(unused)) if clock::now() < from + LEASE => again = unused,
                other => return Err(format!("in front, {n}: {other:?}")),
            }
        }
        println!("       chosen {:?} after it was asked for", clock::now().since(from));
        h.give_back();
        form::wait("Save", || (s.told().iter().filter(|t| *t == "Save").count() == n).then_some(()));
    }
    Ok(())
}

/// After an error an agent does it another way, so by then nothing may have been done, not even the cursor moved.
fn an_error_did_nothing(s: &dyn Stage) -> Result<(), String> {
    let (h, soon) = (s.hands(), || clock::now() + LONGEST_CALL);
    let app = h.find("Contract").ok_or("the form isn't there")?;
    let named = |view: &View, name: &str| view.controls.iter().find(|c| c.label == name).cloned();
    type Step = fn(Control) -> Action;
    let steps: [(&str, Step); 6] = [
        ("Fixed", |c| Action::Write(c, "other".into())),
        ("Go", |c| Action::Set(c, 7.0)),
        ("Go", Action::Open),
        ("Volume", |c| Action::Set(c, 999.0)),
        ("Off", Action::Press),
        // Last, since it closes the window.
        ("Shut", Action::Press),
    ];
    for (name, step) in steps {
        let view = h.read(&app, Scope::Whole, soon()).map_err(|e| format!("{e:?}"))?;
        let action = step(named(&view, name).ok_or(format!("no {name}"))?);
        let what = format!("{action:?}").split('(').next().unwrap_or_default().to_owned();
        let table = Table::new(Caller::at(Level::Full), Vec::new());
        let case = Case {
            app: app.clone(),
            action,
            view: &view,
            marked: false,
            stood: false,
            gone: &[],
            now: clock::now(),
        };
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
            println!("       {what} {name}: the guard says no");
            continue;
        };
        let told = s.told();
        let done = h.act(permit, soon());
        println!("       {what} {name}: {done:?}");
        // What it did would show by then.
        std::thread::park_timeout(Duration::from_millis(300));
        if done.is_ok() {
            continue;
        }
        let now = h.read(&app, Scope::Whole, soon()).map_err(|e| format!("after {name}: {e:?}"))?;
        if s.told() != told || now.focus != view.focus || now.controls != view.controls {
            return Err(format!("{what} {name} said {done:?}, but something was done: {:?}", s.told()));
        }
    }
    // It was done, and nothing else may be said of it than that, or that nobody knows.
    if s.told().last().is_none_or(|t| t != "Shut") { Err("it wasn't shut".into()) } else { Ok(()) }
}

/// A click on "Trash" shows what is in there, but in what asks where something goes it moves it.
fn tells_a_popover(s: &dyn Stage) -> Result<(), String> {
    let (h, soon) = (s.hands(), || clock::now() + LONGEST_CALL);
    let app = h.find("Contract").ok_or("the form isn't there")?;
    let view = h.read(&app, Scope::Whole, soon()).map_err(|e| format!("{e:?}"))?;
    let button = view.controls.iter().find(|c| c.label == "Move").cloned().ok_or("no Move")?;
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let action = Action::Press(button);
    let case = Case {
        app: app.clone(),
        action,
        view: &view,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
        return Err("the guard says no".into());
    };
    h.act(permit, soon()).map_err(|e| format!("{e:?}"))?;
    let view = form::wait("the popover to be read", || {
        let view = h.read(&app, Scope::Whole, soon()).ok()?;
        view.controls.iter().any(|c| c.label == "Trash").then_some(view)
    });
    view.controls.iter().for_each(|c| println!("       {}{}", " ".repeat(c.depth.into()), c.line()));
    let trash = view.controls.iter().position(|c| c.label == "Trash").ok_or("no Trash")?;
    let depth = view.controls[trash].depth;
    let around = view.controls[..trash].iter().rfind(|c| c.depth < depth && c.role != Role::Group);
    if around.is_none_or(|c| c.role != Role::Dialog) {
        return Err(format!("it is in {around:?}"));
    }
    if view.texts().any(|t| t == "Move to") { Ok(()) } else { Err("what it asks is missing".into()) }
}

/// A row's parts are used again for other rows, so a button that was told in Anna's may be Bob's by now. Either it still
/// removes who it was told with, or nothing is done. First in rows with a name to read, then in rows whose name is a button.
fn used_again(s: &dyn Stage) -> Result<(), String> {
    let (h, soon) = (s.hands(), || clock::now() + LONGEST_CALL);
    let app = h.find("Contract").ok_or("the form isn't there")?;
    let read = || h.read(&app, Scope::Whole, soon()).map_err(|e| format!("{e:?}"));
    let leave = |view: &View, action| {
        let table = Table::new(Caller::at(Level::Full), Vec::new());
        let case = Case {
            app: app.clone(),
            action,
            view,
            marked: false,
            stood: false,
            gone: &[],
            now: clock::now(),
        };
        match Guard::default().judge(&table, case, None) {
            Verdict::Go(permit) => Ok(permit),
            no => Err(format!("{no:?}")),
        }
    };
    let press = |name: &str| {
        let view = read()?;
        let button = view.controls.iter().find(|c| c.label == name).cloned().ok_or(format!("no {name}"))?;
        h.act(leave(&view, Action::Press(button))?, soon()).map_err(|e| format!("{name}: {e:?}"))?;
        form::wait(name, || s.told().iter().any(|t| t == name).then_some(()));
        Ok::<(), String>(())
    };
    // Leave to press the button in this one's row, as it is told now.
    let remove = |name: &str| {
        let view = read()?;
        let row =
            view.controls.iter().position(|c| c.words().starts_with(name)).ok_or(format!("no {name}"))?;
        let button = view.controls[row..].iter().find(|c| c.label == "Remove").cloned().ok_or("no Remove")?;
        leave(&view, Action::Press(button))
    };
    let removed = || s.told().into_iter().filter(|t| t.starts_with("Remove ")).collect::<Vec<_>>();
    for shown in ["People", "Files"] {
        press(shown)?;
        let was = removed().len();
        let annas = remove("Anna")?;
        press("Swap")?;
        let done = h.act(annas, soon());
        println!("       {shown}: Anna's button, now Bob's: {done:?}");
        if !matches!(done, Err(Trouble::Changed | Trouble::Gone)) {
            return Err(format!("{shown}: it was used: {:?}", removed()));
        }
        h.act(remove("Anna")?, soon()).map_err(|e| format!("{shown}: Anna's button now: {e:?}"))?;
        form::wait("Anna to be removed", || (removed().len() > was).then_some(()));
        if removed()[was..] != ["Remove Anna"] {
            return Err(format!("{shown}: {:?}", removed()));
        }
        // What AppKit itself does with them, as the table is scrolled.
        let names = ["Anna", "Bob", "Guest 3", "Guest 4"];
        let before = names.iter().map(|n| remove(n)).collect::<Result<Vec<_>, _>>()?;
        press("Page")?;
        for (name, permit) in names.iter().zip(before) {
            let was = removed().len();
            let done = h.act(permit, soon());
            std::thread::park_timeout(Duration::from_millis(200));
            let now = removed().split_off(was);
            println!("       {shown}: the button of {name}, scrolled away: {done:?}, {now:?}");
            if now.iter().any(|t| *t != format!("Remove {name}")) || done.is_err() && !now.is_empty() {
                return Err(format!("{shown}: the button of {name}: {done:?}, and {now:?}"));
            }
        }
    }
    Ok(())
}

/// Only the two apps are opened, again and again.
fn opens_only() {
    let folder = std::env::temp_dir().join(format!("thirdhand-opens-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let minutes: u64 = std::env::var("MINUTES").unwrap().parse().unwrap();
    let (began, mut rounds, mut wrong) = (clock::now(), 0_usize, 0);
    while clock::now().since(began) < Duration::from_secs(60 * minutes) && wrong < 20 {
        let running =
            || std::process::Command::new("pgrep").args(["-x", "Contract|Someone"]).output().unwrap();
        form::wait("the last ones to end", || running().stdout.is_empty().then_some(()));
        rounds += 1;
        let (ends, mut seen) = (std::sync::atomic::AtomicBool::new(false), Vec::new());
        let bad = std::thread::scope(|s| {
            // Every change in the order of the windows, from before the first app is started.
            s.spawn(|| {
                let mut last = Vec::new();
                while !ends.load(std::sync::atomic::Ordering::Relaxed) {
                    let now = form::lying();
                    if now != last {
                        let at = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs_f64();
                        seen.push(format!("{at:.3} windows from the front (window, process): {now:?}"));
                        last = now;
                    }
                    std::thread::park_timeout(Duration::from_millis(3));
                }
            });
            let bad = catch_unwind(AssertUnwindSafe(|| drop(form::open(&folder, rounds)))).is_err();
            ends.store(true, std::sync::atomic::Ordering::Relaxed);
            bad
        });
        wrong += usize::from(bad);
        // Two that went well, to compare with.
        if bad || rounds <= 2 {
            println!("ROUND {rounds} {}", if bad { "went wrong" } else { "went well" });
            for book in [format!("{rounds}.txt.events"), format!("{rounds}-someone.txt.events")] {
                seen.extend(
                    std::fs::read_to_string(folder.join(book)).unwrap_or_default().lines().map(str::to_owned),
                );
            }
            seen.sort();
            seen.iter().for_each(|line| println!("       {line}"));
        }
    }
    println!("ok     RESULT: {wrong} of {rounds} rounds went wrong");
}

/// Runs every test on a form of its own, and says whether all passed.
fn all() -> bool {
    let folder = std::env::temp_dir().join(format!("thirdhand-contract-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let own: &[(&str, Test)] = &[
        ("Save works within one lease", saves_in_a_lease),
        ("an error means that nothing was done", an_error_did_nothing),
        ("a popover is told as a dialog", tells_a_popover),
        ("a control used again for another row isn't pressed", used_again),
    ];
    let tests = || ALL.iter().chain(own).enumerate();
    let failed = tests().filter(|(n, (name, test))| {
        let began = clock::now();
        let done = catch_unwind(AssertUnwindSafe(|| {
            // It is found by its name, so the last one has to be gone.
            let gone = || Mac::default().find("Contract").is_none_or(|a| !a.running);
            form::wait("the last form to end", || gone().then_some(()));
            let desk = Desk { mac: Mac::default(), form: form::open(&folder, *n) };
            let theirs = Some(desk.form.theirs.into());
            form::wait("the record to show the other app", || (front::now().app == theirs).then_some(()));
            let done = test(&desk);
            println!("       told {:?}", desk.told());
            done
        }));
        front::give_back();
        let why = match done {
            Ok(Ok(())) => None,
            Ok(Err(why)) => Some(why),
            Err(_) => Some("it panicked".into()),
        };
        let how = if why.is_none() { "ok    " } else { "FAILED" };
        println!("{how} {name} ({:?})", clock::now().since(began));
        why.iter().for_each(|why| println!("       {why}"));
        why.is_some()
    });
    let failed = failed.count();
    println!("{failed} of {} failed", tests().count());
    let _ = std::fs::remove_dir_all(&folder);
    failed == 0
}
