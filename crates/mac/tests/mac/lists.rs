//! Lists that don't go as they should: one that comes when the person has gone on elsewhere, one that is slow to shut and one that
//! doesn't.

use std::ptr::NonNull;

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint};
use objc2_core_graphics::{
    CGEventType, CGMouseButton, CGWindowLevelForKey, CGWindowLevelKey, CGWindowListCopyWindowInfo,
    CGWindowListOption, kCGWindowIsOnscreen, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};

use super::*;

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// The person's own.
fn click(at: CGPoint) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for what in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(source.as_deref(), what, at, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
}

fn count(told: &[String], what: &str) -> usize {
    told.iter().filter(|t| *t == what).count()
}

fn opened(folder: &Path, n: usize) -> (Form, Engine) {
    let form = form::open(folder, n);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    engine.look(&call(), Some("Contract"), None, None);
    (form, engine)
}

/// Puts the window in use of this app further to the right.
fn aside(pid: u32) {
    let mut window: *const CFType = std::ptr::null();
    let mut at = CGPoint::new(300.0, 60.0);
    // SAFETY: a number, names, and places of ours to write to and to read from. What it gives is ours to let go of.
    let said = unsafe {
        let app = AXUIElement::new_application(pid as i32);
        app.copy_attribute_value(&CFString::from_static_str("AXFocusedWindow"), NonNull::from(&mut window));
        let window = CFRetained::from_raw(NonNull::new(window.cast_mut()).expect("no window in use"));
        let at = AXValue::new(AXValueType::CGPoint, NonNull::from(&mut at).cast()).unwrap();
        window
            .downcast_ref::<AXUIElement>()
            .unwrap()
            .set_attribute_value(&CFString::from_static_str("AXPosition"), &at)
    };
    assert_eq!(said.0, 0, "their window can't be moved");
}

/// The windows of this app on every desktop, also those out of sight: the number, the level and whether it is on the screen.
fn of_app(pid: u32) -> Vec<(i64, i64, bool)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionAll, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    let of = |w: &CFDictionary<CFString, CFType>| {
        let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        // SAFETY: names that the system defines and never changes.
        let (id, level, owner, seen) =
            unsafe { (kCGWindowNumber, kCGWindowLayer, kCGWindowOwnerPID, kCGWindowIsOnscreen) };
        (number(owner)? == i64::from(pid)).then_some((number(id)?, number(level)?, w.get(seen).is_some()))
    };
    all.iter().filter_map(|w| of(&w)).collect()
}

/// The next letter that they type has to be in their app, and nothing may have pressed the form's Cancel.
fn letter_is_theirs(form: &Form) {
    let had = count(&form.told_by(1), "a letter");
    letter_a();
    form::wait("their letter in their app", || (count(&form.told_by(1), "a letter") > had).then_some(()));
    let told = form.told();
    assert!(count(&told, "a letter") == 0 && count(&told, "Cancel") == 0, "the form was told {told:?}");
}

/// The list was asked for, and before it is there they click in their own app. It comes up all the same, over what they do.
pub(super) fn after_a_click(folder: &Path) {
    let (form, engine) = opened(folder, 90);
    let mut wrong = Vec::new();
    // Theirs lies right over the form, and here a part of it has to be beside that.
    aside(form.theirs);
    for (name, after) in [("Late", 20), ("Late", 50), ("Later", 20), ("Later", 50)] {
        let at =
            form::wait("a place where their window is on top", || seen::seen_of(form.theirs, &[form.run]));
        let (asks, asked) =
            (format!("menu asked {name}"), count(&form.told(), &format!("menu asked {name}")));
        let (out, changes, _) = std::thread::scope(|s| {
            s.spawn(|| {
                form::wait("the press", || (count(&form.told(), &asks) > asked).then_some(()));
                pause(after);
                let had = count(&form.told_by(1), "click");
                click(at);
                form::wait("their click", || (count(&form.told_by(1), "click") > had).then_some(()));
            });
            choose_and_watch(&engine, &form, name)
        });
        letter_is_theirs(&form);
        let shut = matches!(changes[..], [came, went] if went - came < Duration::from_millis(300));
        let said =
            matches!(out.receipts.last(), Some(Receipt::Failed(r)) if r.words.contains("may still open"));
        if !shut || !said || form::front() != Some(form.theirs) {
            wrong.push(format!("{name}, a click {after} ms after: {changes:?}, {:?}", out.receipts));
        }
        pause(1100);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Its app is busy between being told to shut it and doing so. An Escape that is sent then presses Cancel in the form.
pub(super) fn slow_to_shut(folder: &Path) {
    let (form, engine) = opened(folder, 91);
    for n in 1..=3 {
        let (out, changes, _) = choose_and_watch(&engine, &form, "Slow");
        println!("       the form says {:?}", form.told());
        let [came, went] = changes[..] else { panic!("it comes up once, and goes: {changes:?}") };
        assert!(went - came >= Duration::from_millis(500), "it wasn't slow, so this shows nothing");
        assert!(count(&form.told(), "menu told to shut") >= n, "nobody told it to shut");
        assert!(
            matches!(out.receipts.last(), Some(Receipt::Failed(r)) if r.words.contains("may have the person's keyboard")),
            "{:?}",
            out.receipts
        );
        assert!(
            !form.told().iter().any(|t| t.contains("Escape in the form")),
            "a key of ours went to the form"
        );
        letter_is_theirs(&form);
        pause(1100);
    }
}

/// The person ends our list themselves, by Return and by Escape, and as it goes it says that it has no menu any more. A key of theirs that
/// comes as the list is gone already can reach the form, so there it counts whose Escape it was.
pub(super) fn they_shut_it(folder: &Path) {
    let (form, engine) = opened(folder, 93);
    for (name, code) in [("Return", 36), ("Escape", 53)] {
        for n in 1..=5 {
            let had = form.told().len();
            let steps = json!([{"do": "choose", "target": "Quick", "text": "Business"}]);
            let out = std::thread::scope(|s| {
                s.spawn(|| {
                    let open =
                        || form.told()[had..].iter().any(|t| t.starts_with("menu begins")).then_some(());
                    form::wait("the list", open);
                    press(code, 1);
                });
                engine.act(&call(), "Contract", &steps)
            });
            pause(1200);
            let told = form.told().split_off(had);
            println!("       {name} {n}: the form says {told:?}, {:?}", out.receipts);
            let escapes = |whose| told.iter().filter(|t| t.ends_with(whose) && t.contains("Escape")).count();
            assert_eq!(escapes("ours"), 0, "a key of ours went to the form");
            assert!(count(&told, "Cancel") <= escapes("theirs"), "Cancel was pressed, and not by them");
        }
    }
}

/// What stands there won't shut. After the 10 s it still counts as open: their keys are told, and no other list is opened.
pub(super) fn stands(folder: &Path) {
    let (form, engine) = opened(folder, 92);
    let words = |out: &Outcome| match out.receipts.last() {
        Some(Receipt::Failed(r)) => r.words.clone(),
        other => format!("{other:?}"),
    };
    let quick = json!([{"do": "choose", "target": "Quick", "text": "Business"}]);
    let from = clock::now();
    let first =
        engine.act(&call(), "Contract", &json!([{"do": "choose", "target": "Stands", "text": "Business"}]));
    assert!(words(&first).contains("may have the person's keyboard"), "{}", words(&first));
    let gone = || count(&form.told(), "menu stands no longer") > 0;
    pause((11_000_u64).saturating_sub(clock::now().since(from).as_millis() as u64));
    assert!(!gone(), "it is gone already, so this shows nothing");
    letter_is_theirs(&form);
    // Their list's own menu is gone since it was told to shut, and something of it is still seen: an Escape would go to the form.
    let of_form = form.told();
    assert!(count(&of_form, "menu ends, app active: false") == 1, "its menu isn't gone: {of_form:?}");
    assert!(!of_form.iter().any(|t| t.contains("Escape")), "a key of ours went to the form: {of_form:?}");
    // The first one hears of the key, which ends it. The next is refused for the list alone.
    let told = engine.act(&call(), "Contract", &quick);
    assert!(told.text.contains(KEY_WENT), "nobody was told of the key: {}", told.text);
    let second = engine.act(&call(), "Contract", &quick);
    println!("       {:.1?} after it:\n{}", clock::now().since(from), text(&second));
    assert!(!gone(), "it went meanwhile, so this shows nothing");
    assert!(words(&second).contains("still stands open"), "{}", words(&second));
    assert_eq!(count(&form.told(), "menu asked Quick"), 0, "another list was opened");
    form::wait("it to be gone", || gone().then_some(()));
    println!("       told to be gone, and the window server has {:?}", of_app(form.run));
    pause(1100);
    println!("       1.1 s later it has {:?}", of_app(form.run));
    let third = engine.act(&call(), "Contract", &quick);
    assert!(matches!(third.receipts.last(), Some(Receipt::Confirmed(_))), "{:?}", third.receipts);
    letter_is_theirs(&form);
}

/// The numbers of what the form has at the level of menus, on whichever desktop, and whether each is on the screen.
fn at_menus(form: &Form) -> Vec<(i64, bool)> {
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    of_app(form.run).into_iter().filter(|(_, at, _)| *at == level).map(|(id, _, seen)| (id, seen)).collect()
}

/// An app can take its list off the screen and keep the window. That one is shut, though the window server still has it.
pub(super) fn kept(folder: &Path) {
    let (form, engine) = opened(folder, 94);
    let before = at_menus(&form);
    let first =
        engine.act(&call(), "Contract", &json!([{"do": "choose", "target": "Kept", "text": "Business"}]));
    println!("       {:?}", first.receipts);
    form::wait("it to be out of sight", || (count(&form.told(), "menu kept") > 0).then_some(()));
    pause(1000);
    letter_is_theirs(&form);
    let quick = json!([{"do": "choose", "target": "Quick", "text": "Business"}]);
    let next = engine.act(&call(), "Contract", &quick);
    let now = at_menus(&form);
    println!("       1 s after it, {:?}, at the level of menus {before:?} and then {now:?}", next.receipts);
    assert!(now.iter().any(|w| !w.1 && !before.iter().any(|b| b.0 == w.0)), "it isn't kept: {now:?}");
    assert!(
        matches!(next.receipts.last(), Some(Receipt::Confirmed(_))),
        "it counts as open: {}",
        text(&next)
    );
    assert!(!next.text.contains(KEY_WENT), "their key is told as gone there: {}", text(&next));
    assert!(!form.told().iter().any(|t| t.contains("Escape")), "a key of ours went to the form");
}

/// A list stands open, and the person goes to another desktop. It isn't on their screen any more, nor is the window of its button, and
/// it is open all the same.
pub(super) fn left_behind(folder: &Path) {
    let (form, engine) = opened(folder, 95);
    let from = clock::now();
    engine.act(&call(), "Contract", &json!([{"do": "choose", "target": "Stands", "text": "Business"}]));
    let seen = at_menus(&form);
    assert!(seen.iter().any(|w| w.1), "it never was on their screen: {seen:?}");
    assert!(Command::new("kill").args(["-USR2", &form.theirs.to_string()]).status().unwrap().success());
    form::wait("full screen", || form.told_by(1).iter().any(|t| t == "full screen").then_some(()));
    pause((11_000_u64).saturating_sub(clock::now().since(from).as_millis() as u64));
    let away = of_app(form.run);
    let quick = json!([{"do": "choose", "target": "Quick", "text": "Business"}]);
    let next = engine.act(&call(), "Contract", &quick);
    println!(
        "       {:.1?} after it, {:?}, the form's windows {away:?}",
        clock::now().since(from),
        next.receipts
    );
    assert!(count(&form.told(), "menu stands no longer") == 0, "it is gone already, so this shows nothing");
    assert!(!away.iter().any(|w| w.2), "the form is still on their screen, so this shows nothing: {away:?}");
    assert!(next.text.contains("still stands open"), "it counts as shut: {}", text(&next));
    // They come back while it stands. Whether its button's window is there before it is printed, and nothing hangs on it.
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(form.run as i32).unwrap();
    app.activateWithOptions(NSApplicationActivationOptions::empty());
    let (back, mut last) = (clock::now(), (false, false));
    while count(&form.told(), "menu stands no longer") == 0 {
        let now = of_app(form.run).into_iter().filter(|w| w.2);
        let now = now.fold((false, false), |(window, list), w| (window || w.1 == 0, list || w.1 > 0));
        if now != last {
            println!(
                "       back, {:.1?} after: the window is there {}, the list {}",
                clock::now().since(back),
                now.0,
                now.1
            );
            last = now;
        }
        pause(4);
    }
    form::wait("it to be gone", || (count(&form.told(), "menu stands no longer") > 0).then_some(()));
}

/// Chooses in this list, and says how the step ended, when the list came up and went, by a clock of the test's own, and the longest time
/// between two looks for it.
pub(super) fn choose_and_watch(
    engine: &Engine,
    form: &Form,
    name: &str,
) -> (Outcome, Vec<Duration>, Duration) {
    let (run, from) = (form.run, clock::now());
    let watch = std::thread::spawn(move || {
        let (mut changes, mut last, mut gap) =
            (Vec::<Duration>::new(), from, (Duration::ZERO, Duration::ZERO));
        while clock::now().since(from) < Duration::from_secs(4) {
            let now = clock::now();
            (gap, last) = (gap.max((now.since(last), last.since(from))), now);
            let menus = form::on_level(CGWindowLevelKey::PopUpMenuWindowLevelKey);
            if menus.iter().any(|w| w.1 == run) == changes.len().is_multiple_of(2) {
                changes.push(clock::now().since(from));
            }
            std::thread::park_timeout(Duration::from_millis(2));
        }
        (changes, gap)
    });
    let out = engine.act(&call(), "Contract", &json!([{"do": "choose", "target": name, "text": "Business"}]));
    println!("       {name}: over after {:?}, {:?}", clock::now().since(from), out.receipts);
    let (changes, gap) = watch.join().unwrap();
    println!(
        "       its list came and went after {} ms, not looked for during {:.1?} at the longest, from {:.1?} on",
        changes.iter().map(|c| format!("{:.1}", c.as_secs_f64() * 1000.0)).collect::<Vec<_>>().join(" and "),
        gap.0,
        gap.1
    );
    (out, changes, gap.0)
}
