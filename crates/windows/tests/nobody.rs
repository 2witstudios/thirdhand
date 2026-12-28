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
    let rounds = [BackFirst];
    let rounds = rounds.into_iter().cycle().take(43);
    for (n, round) in rounds.enumerate() {
        person::put_back(shown(lent));
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(&form, 700);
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
                    pass(&form, 700);
                    if form.front() == Some(lent) {
                        break;
                    }
                }
                seen = form.front() == Some(lent);
            }
            BackFirst => {}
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
        // At the stop they click, and it goes on so many us later.
        let wait = [0u64, 250, 500, 1000, 2000, 4000, 8000][n % 7];
        let made = std::sync::Arc::new(std::sync::Mutex::new(None));
        let there = made.clone();
        *windows_hands::STOP.lock().unwrap() = Some(Box::new(move || {
            let at = std::time::Instant::now();
            person::click(spot);
            while at.elapsed() < Duration::from_micros(wait) { std::hint::spin_loop(); }
            *there.lock().unwrap() = Some(at.elapsed());
        }));
        form.hands.give_back();
        *windows_hands::STOP.lock().unwrap() = None;
        println!("STOPPED {wait} us: {:?}", made.lock().unwrap());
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
            "{} {n} waits {}: {last:?} is in front, put away {away}, it came to that {seen}, {record:?}; {theirs} is \
             theirs, {lent} was lent; at which ms {came:?}",
            if right { "right" } else { "WRONG" }, [0u64, 250, 500, 1000, 2000, 4000, 8000][n % 7]
        );
        if n > 0 && !(right && seen) {
            wrong.push((n, round));
        }
    }
    println!("COUNT {} not back of 39", wrong.len()); assert!(wrong.is_empty(), "{wrong:?}");
}

