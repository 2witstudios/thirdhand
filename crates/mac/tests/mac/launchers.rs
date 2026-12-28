//! For a trial only: whether what the person opens an app with has closed as that app comes, and by how much. Each line begins with
//! LAUNCHER. The time is that of a look at all windows, one after another.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerName,
};

use super::*;

/// The windows over the ordinary ones that these programs have on the screen: number, level and whose.
fn over() -> Vec<(i64, i64, String)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (number, layer, owner) = unsafe { (kCGWindowNumber, kCGWindowLayer, kCGWindowOwnerName) };
    let count = |w: &CFDictionary<CFString, CFType>, key| {
        w.get(key).and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64)).unwrap_or_default()
    };
    let named = |w: &CFDictionary<CFString, CFType>| {
        w.get(owner).and_then(|v| v.downcast_ref::<CFString>().map(ToString::to_string)).unwrap_or_default()
    };
    let known = all.iter().map(|w| (count(&w, number), count(&w, layer), named(&w)));
    known.filter(|(_, _, whose)| ["Spotlight", "Dock", "Launchpad"].contains(&whose.as_str())).collect()
}

fn letters(codes: &[u16]) {
    for code in codes {
        key(*code, CGEventFlags::empty());
        pause(40);
    }
}

fn command(down: bool) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = CGEvent::new_keyboard_event(source.as_deref(), 55, down);
    let flags = if down { CGEventFlags::MaskCommand } else { CGEventFlags::empty() };
    CGEvent::set_flags(event.as_deref(), flags);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
}

pub(crate) fn measured() -> usize {
    const CALCULATOR: [u16; 10] = [8, 0, 37, 8, 32, 37, 0, 17, 31, 15];
    const RETURN: u16 = 36;
    for app in ["Calculator", "TextEdit"] {
        assert!(Command::new("open").args(["-a", app]).status().unwrap().success());
        pause(4000);
    }
    let mac = Mac::default();
    let run = |name: &str| engine::hands::Hands::find(&mac, name).unwrap().run;
    let (calculator, other) = (run("Calculator"), run("TextEdit"));
    for how in ["Spotlight", "switcher", "Launchpad"] {
        let mut after = Vec::new();
        for n in 0..20 {
            // For the switcher the last two decide, and it goes back to the one before.
            for app in [calculator, other] {
                assert!(mac_hands::quirks::bring_without_windows(app));
                form::wait("it in front", || (front::now().app == Some(app)).then_some(()));
                pause(500);
            }
            let before = over();
            let opened = || over().into_iter().filter(|w| !before.contains(w)).collect::<Vec<_>>();
            match how {
                "Spotlight" => key(49, CGEventFlags::MaskCommand),
                "switcher" => {
                    command(true);
                    pause(30);
                    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
                    for down in [true, false] {
                        let event = CGEvent::new_keyboard_event(source.as_deref(), 48, down);
                        CGEvent::set_flags(event.as_deref(), CGEventFlags::MaskCommand);
                        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
                        pause(50);
                    }
                }
                _ => {
                    if !Command::new("open").args(["-a", how]).status().unwrap().success() {
                        println!("LAUNCHER {how}: this Mac has none");
                        break;
                    }
                }
            }
            let from = clock::now();
            while opened().is_empty() && clock::now().since(from) < Duration::from_secs(3) {
                pause(5);
            }
            let up = opened();
            if how != "switcher" {
                pause(700);
                letters(&CALCULATOR);
                pause(1500);
            } else {
                pause(150);
            }
            let from = clock::now();
            if how == "switcher" {
                command(false)
            } else {
                key(RETURN, CGEventFlags::empty())
            }
            let (mut gone, mut came) = (None, None);
            while (gone.is_none() || came.is_none()) && clock::now().since(from) < Duration::from_secs(4) {
                let at = clock::now();
                if gone.is_none() && opened().is_empty() {
                    gone = Some(at.since(from));
                }
                let now = front::now();
                if came.is_none() && now.app == Some(calculator) {
                    came = Some(now.since.since(from));
                }
                pause(2);
            }
            let ms = |d: Option<Duration>| d.map(|d| d.as_secs_f64() * 1000.0);
            let (gone, came) = (ms(gone), ms(came));
            println!(
                "LAUNCHER {how} {n}: closed after {gone:.1?} ms, the app came after {came:.1?} ms, it was {up:?}"
            );
            after.extend(
                gone.zip(came).filter(|_| !up.is_empty()).map(|(gone, came)| (gone - came).round() as i64),
            );
            // Whatever is still open goes.
            key(53, CGEventFlags::empty());
            pause(500);
        }
        after.sort_unstable();
        println!("LAUNCHER {how}: closed so many ms after the app came, 20 tries: {after:?}");
    }
    for app in ["Calculator", "TextEdit"] {
        let _ = Command::new("pkill").args(["-x", app]).status();
    }
    0
}
