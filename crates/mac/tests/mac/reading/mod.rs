//! What is read of the form and of a long list.

use super::*;

/// The form, by its process: every test has a new one, and the last may still be going.
fn found(form: &Form) -> App {
    Mac::default().find(&form.run.to_string()).expect("the form")
}

fn read(mac: &Mac, app: &App) -> View {
    let mut view = None;
    timed("read", || view = Some(mac.read(app, Scope::Whole, soon()).unwrap()));
    view.unwrap()
}

pub(crate) fn reads(form: &Form) {
    let (mac, app) = (Mac::default(), found(form));
    let first = read(&mac, &app);
    println!("{}", first.controls.iter().map(|c| format!("       {}\n", c.line())).collect::<String>());
    let named = |label: &str| {
        first.controls.iter().find(|c| c.label == label).unwrap_or_else(|| panic!("no {label}"))
    };
    for (label, role) in [
        ("Name", Role::Field),
        ("News", Role::Checkbox),
        ("Plan", Role::Popup),
        ("Volume", Role::Slider),
        ("Secret", Role::Field),
        ("Go", Role::Button),
    ] {
        assert_eq!(named(label).role, role, "{label}");
        assert_eq!(named(label).secure, label == "Secret", "{label}");
    }
    assert_eq!(named("Plan").value, "Free");
    assert!(named("Off").disabled && !named("Go").disabled);
    assert!(first.texts().any(|t| t == "Ready"));
    assert!(!format!("{first:?}").contains("hunter2"));
    assert!(!first.cut);
    // Now in one question, since the window is known to be small.
    assert_eq!(first.controls, read(&mac, &app).controls, "the same, with the same numbers");
}

pub(crate) fn finds(form: &Form) {
    let mac = Mac::default();
    for name in ["contract", "dev.purepoint.test.Contract"] {
        let app = mac.find(name).unwrap_or_else(|| panic!("no {name}"));
        assert_eq!((app.name.as_str(), app.running, app.installed), ("Contract", true, false));
    }
    assert!(mac.apps().iter().any(|a| a.run == u64::from(form.run)));
    assert!(mac.find("no app has this name").is_none());
    assert!(!mac.find("Calculator").expect("Calculator is installed").running);
    let gone = App { run: 99_999_999, ..found(form) };
    assert!(matches!(mac.read(&gone, Scope::Whole, soon()), Err(Trouble::Gone)));
}

/// The other app has a list of 60.
fn listed(form: &Form) -> App {
    Mac::default().find(&form.theirs.to_string()).expect("the other app")
}

pub(crate) fn list(form: &Form) {
    let (mac, app) = (Mac::default(), listed(form));
    let first = read(&mac, &app);
    let rows: Vec<_> = first.controls.iter().filter(|c| c.role == Role::Row).collect();
    assert_eq!(rows.len(), 60, "{first:#?}");
    for (n, row) in (1..).zip(&rows) {
        // The words of the row with the secret stand by themselves or make its name; the secret does neither.
        let want = match n {
            3 => "Person 3 · City 3 · Ada".into(),
            50 => "Person 50 · City 50".into(),
            _ => format!("Person {n} · City {n} · Note {n}"),
        };
        assert_eq!(row.label, want);
    }
    let fields: Vec<_> = first.controls.iter().filter(|c| c.role == Role::Field).collect();
    // Only in a window for files is a field in a list the name of an entry, and told as a row.
    let [nick, secret] = fields[..] else { panic!("{fields:?}") };
    assert!(!nick.secure && nick.value == "Ada" && secret.secure, "{fields:?}");
    assert!(!format!("{first:?}").contains("hunter2") && !first.cut);
    // SwiftUI makes a field out of view anew for each read, so it can't keep its number. All else does.
    let lasting = |view: &View| {
        let mut all = view.controls.clone();
        all.iter_mut().filter(|c| c.secure).for_each(|c| c.id = first.controls[0].id);
        all
    };
    assert_eq!(lasting(&first), lasting(&read(&mac, &app)), "the same list, with the same numbers");
    timed("read of what is in view", || {
        let view = mac.read(&app, Scope::Visible, soon()).unwrap();
        assert_eq!(lasting(&view), lasting(&first));
    });
}

pub(crate) fn hangs_in_list(form: &Form) {
    let app = listed(form);
    let from = clock::now();
    assert!(!Mac::default().read(&app, Scope::Whole, soon()).unwrap().cut);
    let whole = clock::now().since(from);
    println!("       read in {whole:?}");
    let limit = whole * 2 + Duration::from_millis(400);
    // The rows out of view are read last, and when that is depends on the machine: a read took from 170 to over 480 ms (run 52468686231).
    // Too soon it hung before them, too late all was read, and what is between is halved.
    let (mut soonest, mut latest, mut cut) = (Duration::ZERO, whole * 3 / 2, false);
    for _ in 0..12 {
        let after = (soonest + latest) / 2;
        // Nothing is known of it yet, so every row has to be read.
        let (mac, stop) = (Mac::default(), clock::now() + after);
        let read = std::thread::scope(|s| {
            let read = s.spawn(|| {
                let from = clock::now();
                let read = mac.read(&app, Scope::Whole, from + limit);
                (read, clock::now().since(from))
            });
            // Looks at the clock: the end of the thread before this one cuts a plain wait short.
            form::wait("the time to stop it", || (clock::now() >= stop).then_some(()));
            signal("-STOP", form.theirs);
            read.join().unwrap()
        });
        signal("-CONT", form.theirs);
        let (read, took) = read;
        println!("       stopped after {after:?}, over after {took:?}");
        assert!(took < limit + Duration::from_millis(100), "{took:?}");
        match read {
            Ok(view) if view.cut => {
                cut = true;
                let said = view.texts().find(|t| t.contains("too slow")).expect("it says what is missing");
                println!("       {said}");
            }
            Ok(view) => {
                latest = after;
                println!("       whole, {} controls", view.controls.len());
            }
            Err(Trouble::Hung) => {
                soonest = after;
                println!("       hung before all that is in view was read");
            }
            other => panic!("{other:?}"),
        }
        form::wait("it to answer again", || Mac::default().read(&app, Scope::Visible, soon()).ok());
        if cut {
            break;
        }
        // One of them was a moment when the machine was slow.
        if latest.saturating_sub(soonest) < Duration::from_millis(4) {
            (soonest, latest) = (Duration::ZERO, whole * 3 / 2);
        }
    }
    assert!(cut, "it never hung while the rows were read");
}

/// The same while it has the front for us. Its windows aren't asked first what they are then, so all of the read can be lost. That has to
/// be said: a view with nothing in it would mean that the app shows nothing.
pub(crate) fn hangs_in_front(form: &Form) {
    let app = listed(form);
    assert!(quirks::bring_without_windows(form.run.into()));
    form::wait("the form in front", || shows(form.run).then_some(()));
    stays(form.run);
    let whole = timed("read from behind", || drop(Mac::default().read(&app, Scope::Whole, soon()).unwrap()));
    let limit = whole * 2 + Duration::from_millis(400);
    let mut lost = 0;
    for n in 1..=10 {
        front::prepare(app.run);
        assert!(front::lend(app.run, TICKET, soon()));
        let ours = front::now();
        assert_eq!((ours.app, ours.theirs), (Some(app.run), Some(form.run.into())));
        let (mac, after) = (Mac::default(), whole * n / 10);
        let from = clock::now();
        let (stop, until) = (from + after, from + limit);
        let read = std::thread::scope(|s| {
            let read = s.spawn(|| mac.read(&app, Scope::Whole, until));
            form::wait("the time to stop it", || (clock::now() >= stop).then_some(()));
            signal("-STOP", form.theirs);
            read.join().unwrap()
        });
        let still = shows(form.theirs);
        signal("-CONT", form.theirs);
        give_back(form.run);
        assert!(still, "it lost the front meanwhile");
        match read {
            Err(Trouble::Hung) => {
                lost += 1;
                println!("       stopped after {after:?}: it is said that it hangs");
            }
            Ok(view) => {
                let rows = view.controls.iter().filter(|c| c.role == Role::Row).count();
                println!("       stopped after {after:?}: {rows} rows, cut: {}", view.cut);
                assert!(
                    rows == 60 || view.texts().any(|t| t.contains("too slow")),
                    "rows are missing, and nothing says so"
                );
            }
            other => panic!("{other:?}"),
        }
        form::wait("it to answer again", || Mac::default().read(&app, Scope::Visible, soon()).ok());
    }
    assert!(lost > 0, "it never hung before all was read");
}

/// All in one thread, which never ends in between: what is only let go when a thread ends would add up here.
pub(crate) fn leaves_nothing(form: &Form) {
    let (mac, app, long) = (Mac::default(), found(form), listed(form));
    let read = |mac: &Mac, app: &App| drop(mac.read(app, Scope::Whole, soon()).unwrap());
    // A loss would be seen: the smallest block there is, lost each time.
    let loses = || {
        std::hint::black_box(Box::leak(Box::new([0u8; 16])));
    };
    // Looking has to leave nothing itself, or each measurement would find that.
    let alone = heap::grows("looks alone", 3200, || {});
    assert!(
        matches!(alone, heap::Told::Nothing),
        "looking at the memory adds to it, or was too slow to tell"
    );
    let lost = heap::grows("a block lost on purpose", 3200, loses);
    assert!(matches!(lost, heap::Told::Lost(_)), "a loss isn't found, or was too slow to tell");
    heap::stays_flat("reads of the form", 3200, || read(&mac, &app));
    // SwiftUI makes most of a list anew for each read, and all of it gets numbers, 212 a read. Every 30 reads or so those
    // that are over are forgotten. By 60 reads their table is as large as it gets (run 52106499755).
    (0..50).for_each(|_| read(&mac, &long));
    heap::stays_flat("reads of the list of 60", 48, || read(&mac, &long));
    heap::stays_flat("new hands and their first read", 1040, || read(&Mac::default(), &app));
}
