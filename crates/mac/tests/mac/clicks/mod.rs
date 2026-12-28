//! Controls on a page that take no press: they are clicked, with the front lent for it, and nothing else is.

use std::time::Duration;

use engine::view::Tick;
use hands::{Action, Answer, App, Hands, Trouble, View};
use mac_hands::{Mac, clock, front};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType, CGMouseButton,
};

use super::{act, lines, named, until};

pub(super) mod through;
mod raw;

pub(super) const PAGE: &str = include_str!("page.html");

/// How many clicks went to what lies over something.
fn hits(view: &View) -> u32 {
    let title = lines(view).into_iter().find(|l| l.contains("H=")).unwrap();
    title.split("H=").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
}

/// What the page says that it did, how many clicks it heard, and what the last thing was.
fn book(view: &View) -> (u32, u32, String) {
    let title = lines(view).into_iter().find(|l| l.contains("F=")).unwrap_or_default();
    let of = |from: &str| title.split(from).nth(1).unwrap_or_default().to_owned();
    let number =
        |from| of(from).chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
    let last = of("last=");
    // The browser adds its own name, and the line how deep it is.
    let end = [" - ", " [", "\"", "”"].iter().filter_map(|e| last.find(e)).min().unwrap_or(last.len());
    (number("F="), number("C="), last[..end].to_owned())
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

fn read(mac: &Mac, app: &App) -> View {
    until(mac, app, "the page of clicks", |v| !v.loading && lines(v).iter().any(|l| l.contains("F=")))
}

fn pointer() -> CGPoint {
    CGEvent::location(CGEvent::new(None).as_deref())
}

/// The person's hand on the mouse.
fn moves(by: f64) {
    let (source, at) = (CGEventSource::new(CGEventSourceStateID::HIDSystemState), pointer());
    let to = CGPoint::new(at.x + by, at.y);
    let kind = CGEventType::MouseMoved;
    let event = CGEvent::new_mouse_event(source.as_deref(), kind, to, CGMouseButton::Left).unwrap();
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
}

/// What came of it: whether it asked for the front, and the answer from there.
struct Came {
    front: bool,
    said: Result<Answer, Trouble>,
}

/// Presses it as the engine does: from behind, and with the front if it is needed. `meanwhile` is what the person does then.
fn press(mac: &Mac, app: &App, name: &str, meanwhile: impl Fn()) -> Came {
    let view = read(mac, app);
    let control = || Action::Press(named(&view, name).unwrap_or_else(|| panic!("no {name}")));
    let said = act(mac, app, &view, control());
    if !matches!(said, Err(Trouble::NeedsFront(_))) {
        return Came { front: false, said };
    }
    pause(1100);
    let (theirs, hand, idle) = (front::now().app, pointer(), mac.person().idle);
    assert!(idle >= Duration::from_secs(1), "nobody touches anything here: {idle:?}");
    let lent = act(mac, app, &view, Action::Front);
    assert!(matches!(lent, Ok(Answer::Shown)), "{lent:?}");
    meanwhile();
    let (moved, from) = (pointer() != hand, clock::now());
    let said = act(mac, app, &view, control());
    let took = clock::now().since(from);
    let still = mac.person().idle;
    mac.give_back();
    let end = clock::now() + Duration::from_secs(1);
    while front::now().app != theirs && clock::now() < end {
        pause(2);
    }
    println!("       {name}: {said:?} with the front, in {took:.0?}");
    assert_eq!(front::now().app, theirs, "{name}: the front didn't go back");
    // Our click isn't the person's, or the front would be taken for theirs.
    pause(700);
    assert_eq!(front::now().app, theirs, "{name}: the front came again");
    assert!(
        moved || still >= Duration::from_secs(1),
        "{name}: our click is taken for the person's: {still:?}"
    );
    assert!(moved || pointer() == hand, "{name}: the pointer is at {:?} and was at {hand:?}", pointer());
    Came { front: true, said }
}

/// Each is done once, also by a page that answers only long after it was asked. If the hands say that they did nothing, it isn't done.
fn late(mac: &Mac, app: &App) {
    let mut wrong = Vec::new();
    for (busy, long) in [("Busy 200", 200), ("Busy 500", 500), ("Busy 1000", 1000), ("Busy 2000", 2000)] {
        for name in ["Open tab", "Own two", "Shadow tick", "Plain tick", "Plain button"] {
            // Busy as it is first asked, or only once the front is lent. The plain ones never need that.
            for from_front in [false, true].into_iter().take(if name.starts_with("Plain") { 1 } else { 2 }) {
                let presses = |name: &str| {
                    let view = read(mac, app);
                    act(mac, app, &view, Action::Press(named(&view, name).unwrap())).unwrap();
                };
                presses("Again");
                pause(150);
                let view = read(mac, app);
                let press = |name: &str| Action::Press(named(&view, name).unwrap());
                let busies = || assert!(act(mac, app, &view, press(busy)).is_ok());
                if !from_front {
                    busies();
                    pause(25);
                }
                let mut said = act(mac, app, &view, press(name));
                if matches!(said, Err(Trouble::NeedsFront(_))) {
                    pause(1100);
                    let lent = act(mac, app, &view, Action::Front);
                    assert!(matches!(lent, Ok(Answer::Shown)), "{lent:?}");
                    if from_front {
                        busies();
                        pause(25);
                    }
                    said = act(mac, app, &view, press(name));
                    mac.give_back();
                }
                pause(long + 500);
                let title = lines(&read(mac, app)).into_iter().find(|l| l.contains("E=")).unwrap();
                let events = title.split("E=").nth(1).unwrap().split(" last=").next().unwrap().to_owned();
                let did = events.matches(&format!("{name}:did")).count();
                let ok = did == usize::from(said.is_ok());
                println!(
                    "{} {name}, {busy}, in front {from_front}: done {did} times, {said:?}: {events}",
                    if ok { "ok    " } else { "WRONG " }
                );
                if !ok {
                    wrong.push(format!("{name}, {busy}: {did} times, {said:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
}

pub(super) fn tries(browser: &str, mac: &Mac, app: &App) {
    // Chrome alone leaves these without a press. Safari names one for each, and it works from behind.
    let chrome = browser == "Google Chrome";
    let nothing = || {};
    let mut failed = Vec::new();
    let mut check = |name: &str, front: bool, tick: Option<Tick>, does: u32, clicks: Option<u32>| {
        let before = book(&read(mac, app));
        let came = press(mac, app, name, nothing);
        pause(300);
        let view = read(mac, app);
        let (now, is) = (book(&view), named(&view, name).unwrap());
        // Without a state to show, nobody says that it was told.
        let said = if front && tick.is_none() && !is.selected { Answer::Shown } else { Answer::Told };
        let good = came.front == front
            && matches!(came.said, Ok(answer) if answer == said)
            && is.tick == tick
            && now.0 - before.0 == does
            && clicks.is_none_or(|n| now.1 - before.1 == n);
        println!(
            "{} {name}: {:?}, {before:?}, then {now:?}, {:?}",
            if good { "ok    " } else { "WRONG " },
            came.said,
            is.tick
        );
        if !good {
            failed.push(name.to_owned());
        }
    };
    let (on, off) = (Some(Tick::On), Some(Tick::Off));
    // What takes a press is pressed, once and from behind.
    check("Plain button", false, None, 1, Some(1));
    check("Plain tick", false, on, 1, None);
    // Safari tells a tab as a radio button, so it has a tick there.
    let tab = if chrome { None } else { on };
    check("Open tab", chrome, tab, 1, Some(1));
    for (name, tick, does) in [
        ("Own two", on, 1),
        ("Own one", on, 1),
        ("Shadow button", None, 1),
        ("Shadow tab", tab, 1),
        ("Shadow tick", on, 1),
        ("Shadow tick", off, 1),
        // It hears the click and stays as it is. It gets one, and not another.
        ("Stubborn tick", off, 1),
        // It has to be brought into view first, and the bar at the top doesn't lie over it then.
        ("Far button", None, 1),
    ] {
        check(name, chrome, tick, does, Some(1));
    }
    assert!(failed.is_empty(), "{browser}: {failed:?}");
    if !chrome {
        return;
    }
    // What lies under something else gets no click, and that it heard none is seen below. The page says so from behind.
    let before = book(&read(mac, app));
    let covered = press(mac, app, "Covered button", nothing);
    assert!(matches!(covered.said, Err(Trouble::Cannot(_))) && !covered.front, "{:?}", covered.said);
    // The person takes the mouse just before: no click, and the engine waits for them.
    let begun = press(mac, app, "Shadow button", || moves(40.0));
    assert!(begun.front && matches!(begun.said, Err(Trouble::Changed)), "{:?}", begun.said);
    pause(300);
    assert_eq!(book(&read(mac, app)), before, "the page heard a click");
    // The page lays something over all of it once the front was lent, and Chrome still knows what was there before.
    let cover = || {
        let view = read(mac, app);
        act(mac, app, &view, Action::Press(named(&view, "Cover all").unwrap())).unwrap();
    };
    for _ in 0..5 {
        let late = press(mac, app, "Shadow button", cover);
        assert!(late.front && matches!(late.said, Err(Trouble::Cannot(_))), "{:?}", late.said);
        cover();
        pause(200);
    }
    let after = book(&read(mac, app));
    // The ten clicks are those of the button that covers and uncovers.
    assert_eq!((after.0, after.1), (before.0, before.1 + 10), "the page heard a click");
    let view = read(mac, app);
    let mut took: Vec<_> = (0..40)
        .map(|_| {
            let from = clock::now();
            act(mac, app, &view, Action::Press(named(&view, "Plain button").unwrap())).unwrap();
            clock::now().since(from)
        })
        .collect();
    took.sort();
    println!("       a plain button, 40 presses: median {:?}, longest {:?}", took[20], took[39]);
    late(mac, app);
    through::tries(browser, mac, app);
}
