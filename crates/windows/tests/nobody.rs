//! The person chooses with the taskbar, or leaves the list of Alt+Tab, just as the front goes back. Each order of the
//! two is forced here, as by chance the bad ones come in one click of twenty.
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::record::Who;
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::contract::Stage;
use hands::{Action, Hands, LONGEST_CALL, Scope};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

mod person;
mod stage;
use person::{chosen, kind_in_front, minimised, press, shown, switch_to, switching, tap};
use stage::{Form, folder, open, wait};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Round {
    /// They click on the button of the app that was lent the front, and it is in front before the front is given back.
    /// The first click puts it away if Windows knows by then that it has the front, and another brings it back.
    ClickFirst,
    /// The front is given back in the moment of their click, so the app comes after their own.
    BackFirst,
    /// They leave the list of Alt+Tab with Escape. Nothing was chosen.
    Escape,
    /// They end the same list on the app that was lent the front.
    OnIt,
    /// The same two, over before the front is given back. The app that was lent it is there, then the list, then that app
    /// again.
    EscapeFirst,
    OnItFirst,
    /// Nobody touches anything.
    Nobody,
}
use Round::*;

fn pass(form: &Form, ms: u64) {
    let end = form.hands.now() + Duration::from_millis(ms);
    while form.hands.now() < end {
        std::thread::yield_now();
    }
}

/// Lends the app the front, or presses this button in it from behind.
fn act(form: &Form, press: Option<&str>) {
    let app = form.hands.find("Contract").unwrap();
    let view = form.hands.read(&app, Scope::Whole, form.hands.now() + LONGEST_CALL).unwrap();
    let button = press.map(|label| view.controls.iter().find(|c| c.label == label).unwrap().clone());
    let action = button.map_or(Action::Front, Action::Press);
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let now = form.hands.now();
    let case = Case { app: app.clone(), action, view: &view, gone: &[], marked: false, stood: false, now };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    form.hands.act(permit, form.hands.now() + LONGEST_CALL).unwrap();
}

#[test]
#[ignore = "opens windows and takes the front"]
fn what_they_chose_stays_and_what_they_left_goes_back() {
    let folder = folder("chosen");
    let form = open(&folder, 0, "form");
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let mut wrong = Vec::new();
    // Windows brings no list for the first Alt+Tab of all, so the first round of it doesn't count.
    let rounds = [Nobody];
    let rounds = rounds.into_iter().cycle().take(40);
    for (n, round) in rounds.enumerate() {
        person::put_back(shown(lent));
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(&form, 1000);
        let spot = if [ClickFirst, BackFirst].contains(&round) {
            person::on_the_taskbar("Contract")
        } else {
            (0, 0)
        };
        act(&form, None);
        // Long enough that no old click or key could count as what brought the app.
        pass(&form, 300);
        let mut seen = true;
        match round {
            ClickFirst => {
                for _ in 0..2 {
                    person::click(spot);
                    // Not so soon that Windows takes two for a double click.
                    pass(&form, 1000);
                    if form.front() == Some(lent) {
                        break;
                    }
                }
                seen = form.front() == Some(lent);
            }
            BackFirst => person::click(spot),
            Escape | OnIt | EscapeFirst | OnItFirst => {
                press(VK_MENU, false);
                tap(VK_TAB);
                let end = form.hands.now() + Duration::from_secs(2);
                while !switching() && form.hands.now() < end {
                    std::thread::yield_now();
                }
                seen = switching();
                pass(&form, 300);
                if [OnIt, OnItFirst].contains(&round) {
                    // Back to the first in the list, which is the one in front.
                    press(VK_SHIFT, false);
                    tap(VK_TAB);
                    press(VK_SHIFT, true);
                    pass(&form, 300);
                }
            }
            Nobody => {}
        }
        let ends = || {
            if [Escape, EscapeFirst].contains(&round) {
                tap(VK_ESCAPE);
            }
            press(VK_MENU, true);
            wait(&form.hands, "what they chose", || chosen().is_some());
        };
        if [EscapeFirst, OnItFirst].contains(&round) {
            ends();
            pass(&form, 700);
        }
        form.hands.give_back();
        if [Escape, OnIt].contains(&round) {
            pass(&form, 200);
            ends();
        }
        // Who came to the front from here on, and when.
        let (mut came, begun) = (Vec::new(), form.hands.now());
        while form.hands.now().since(begun) < Duration::from_millis(1500) {
            let now = (form.front(), kind_in_front());
            if came.last().is_none_or(|(_, last)| *last != now) {
                came.push((form.hands.now().since(begun).as_millis(), now));
            }
            std::thread::yield_now();
        }
        let (last, away) = (form.front(), minimised(shown(lent)));
        let record = form.hands.person().front;
        // A click on the button of the app in front puts that app away: then they are in theirs.
        let right = match round {
            Escape | EscapeFirst | Nobody => last == Some(theirs),
            OnIt | OnItFirst => last == Some(lent) && record.theirs == Some(lent),
            ClickFirst | BackFirst => last == Some(if away { theirs } else { lent }) && record.theirs == last,
        };
        println!(
            "{} {n} {round:?}: {last:?} is in front, put away {away}, it came to that {seen}, {record:?}; {theirs} is \
             theirs, {lent} was lent; at which ms {came:?}",
            if right { "right" } else { "WRONG" }
        );
        if n > 0 && !(right && seen) {
            wrong.push((n, round));
        }
    }
    println!("COUNT {} not back of 39", wrong.len()); assert!(wrong.is_empty(), "{wrong:?}");
}

/// Return chooses nothing in a start menu that was only just opened. Had it, the menu would close without another key of
/// the person's. So this Escape says that it is ours.
fn closed() -> bool {
    let open = kind_in_front() == "Windows.UI.Core.CoreWindow";
    if open {
        for flags in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
            // SAFETY: takes numbers.
            unsafe { keybd_event(VK_ESCAPE.0 as u8, 0, flags, 0x3368_6E64) };
        }
        std::thread::park_timeout(Duration::from_millis(200));
    }
    !open
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Calls {
    /// They click in their own app.
    Click,
    /// They click on the taskbar, and it stays in front until the app comes.
    Taskbar,
    /// They choose with Return in the start menu. It closes, and their own app is there until the other comes.
    Menu,
    /// The same, and they click in their own app while they wait.
    MenuAndOn,
    /// They leave the start menu with Escape.
    Left,
}

/// An app that comes so soon after they called one is taken for the one they called, and one that comes much later isn't.
/// Only the time tells there. So where the two meet nobody can tell, and the app is left where it is, by our doing. But if
/// they chose something with the taskbar or in the start menu, a slow app is theirs, too.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_that_comes_a_while_after_they_called_one() {
    let folder = folder("second");
    let form = open(&folder, 0, "form");
    let (theirs, ours) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let mut wrong = Vec::new();
    let rounds = [
        (Calls::Click, 300),
        (Calls::Click, 1000),
        (Calls::Click, 1600),
        (Calls::Taskbar, 2500),
        (Calls::Menu, 2500),
        (Calls::Click, 960),
        (Calls::MenuAndOn, 2500),
        (Calls::Click, 1040),
        (Calls::Left, 2500),
    ];
    let their_app = || {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
    };
    for (n, (calls, after)) in rounds.into_iter().cycle().take(27).enumerate() {
        their_app();
        pass(&form, 1000);
        act(&form, Some("Go"));
        if [Calls::Menu, Calls::MenuAndOn, Calls::Left].contains(&calls) {
            tap(VK_LWIN);
            wait(&form.hands, "the start menu", || kind_in_front() == "Windows.UI.Core.CoreWindow");
            pass(&form, 300);
            tap(if calls == Calls::Left { VK_ESCAPE } else { VK_RETURN });
            pass(&form, 100);
            wait(&form.hands, "the end of the start menu", closed);
        }
        let called = form.hands.now();
        match calls {
            Calls::Click => person::click_in(shown(theirs)),
            Calls::Taskbar => person::click_beside_the_apps(),
            _ => {
                pass(&form, 100);
                their_app();
            }
        }
        if calls == Calls::MenuAndOn {
            pass(&form, 500);
            person::click_in(shown(theirs));
        }
        while form.hands.now().since(called) < Duration::from_millis(after) {
            std::thread::yield_now();
        }
        let before = person::what_is_in_front();
        switch_to(shown(ours));
        pass(&form, 1000);
        let (last, front) = (form.front(), form.hands.person().front);
        let right = match (calls, after) {
            (Calls::Click, 1600) | (Calls::Left, _) => last == Some(theirs),
            (Calls::Click, 960..=1040) => {
                last == Some(ours) && front.theirs == Some(theirs) && matches!(front.by, Who::Us(_))
            }
            _ => last == Some(ours) && front.theirs == Some(ours),
        };
        println!(
            "{} {n} {calls:?}: it came after {after} ms, over a {before}; {last:?} is in front, {front:?}; {theirs} is \
             theirs, {ours} came",
            if right { "right" } else { "WRONG" }
        );
        if !right {
            wrong.push((n, calls, after));
        }
    }
    println!("COUNT {} not back of 39", wrong.len()); assert!(wrong.is_empty(), "{wrong:?}");
}
