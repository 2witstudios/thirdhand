//! For a trial only: does Escape by the hands arrive in an app that names no control with the cursor? Each round prints what the hands said,
//! who was in front, and which keys the form wrote down, for a letter sent past the hands as well. Each line begins with ESCAPE.
use hands::contract::Stage;
use mac_hands::quirks;
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID};

use super::*;

const ROUNDS: usize = 6;

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

fn leave(app: &hands::App, view: &View, key: &str) -> Result<Permit, String> {
    let mut told = view.clone();
    let taker = told.controls.iter_mut().find(|c| c.label == "Name").ok_or("no field")?;
    taker.label = "Other".into();
    told.focus = Some(taker.id);
    let case = Case {
        app: app.clone(),
        action: Action::Keys(Chord::parse(key)?, None),
        view: &told,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    match Guard::default().judge(&table(), case, None) {
        Verdict::Go(permit) => Ok(permit),
        no => Err(format!("{key}: {no:?}")),
    }
}

fn send(pid: u32, code: u16) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::post_to_pid(pid as i32, event.as_deref());
    }
}

fn bring(pid: u32, what: &str) {
    let mut asked = 0;
    form::wait(what, || {
        if asked % 40 == 0 {
            assert!(quirks::bring_without_windows(pid.into()));
        }
        asked += 1;
        (form::front() == Some(pid) && front::now().app == Some(pid.into())).then_some(())
    });
}

/// What was done, in short: a permit that is given back is long.
fn short(done: &Result<engine::hands::Answer, Trouble>) -> String {
    format!("{done:?}").chars().take(60).collect()
}

pub(crate) fn rounds(s: &dyn Stage) -> Result<(), String> {
    let (h, soon) = (s.hands(), || clock::now() + LONGEST_CALL);
    let app = h.find("Contract").ok_or("the form isn't there")?;
    let view = h.read(&app, Scope::Whole, soon()).map_err(|e| format!("{e:?}"))?;
    let theirs = form::front().ok_or("nobody is in front")?;
    let pid = u32::try_from(app.run).map_err(|e| e.to_string())?;
    // A field is used first, so that the window is ours for the rule about keys.
    let name = view.controls.iter().find(|c| c.label == "Name").ok_or("no field")?;
    let case = Case {
        app: app.clone(),
        action: Action::Focus(name.clone()),
        view: &view,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    let Verdict::Go(permit) = Guard::default().judge(&table(), case, None) else {
        return Err("no leave".into());
    };
    println!("ESCAPE a click first: {}", short(&h.act(permit, soon())));
    for (n, says) in ["its window", "nothing"].into_iter().enumerate() {
        let done = std::process::Command::new("kill").args(["-INFO", &pid.to_string()]).status();
        assert!(done.unwrap().success());
        form::wait("the view that takes keys", || {
            (s.told().iter().filter(|t| *t == "takes keys").count() == n + 1).then_some(())
        });
        for round in 1..=ROUNDS {
            // In half of the rounds other keys are tried just before, as the test does that failed.
            let others = round % 2 == 0;
            bring(theirs, "theirs in front");
            pause(4000);
            bring(pid, "the form in front");
            pause(300);
            if others {
                for key in ["a", "space", "delete", "cmd+v"] {
                    let done = leave(&app, &view, key).map(|p| short(&h.act(p, soon())));
                    println!("       {key}: {done:?}");
                    pause(150);
                }
            }
            let (was, began) = (s.told().len(), clock::now());
            let before = (form::front() == Some(pid), front::now().app == Some(pid.into()));
            let done = short(&h.act(leave(&app, &view, "escape")?, soon()));
            let after = form::front() == Some(pid);
            let keys = || s.told().split_off(was);
            let arrived = |key: &str, from| {
                while clock::now().since(from) < Duration::from_secs(3) {
                    if keys().iter().any(|t| t == key) {
                        return Some(clock::now().since(from));
                    }
                    pause(20);
                }
                None
            };
            let escape = arrived("KEY 53", began);
            let sent = clock::now();
            send(pid, 0);
            let letter = arrived("KEY 0", sent);
            println!(
                "ESCAPE it says that {says} has the cursor, round {round}, others before {others}: in front {before:?} and {after} after, the hands said {done}, Escape arrived {escape:?}, a letter past them {letter:?}, the form wrote {:?}",
                keys()
            );
        }
    }
    Ok(())
}

fn table() -> Table {
    Table::new(Caller::at(Level::Full), Vec::new())
}
