//! What `press` itself does with a key that no control is told to take, and with one that would change a password. The engine judges
//! these first, so here the permits come from a window that was told differently. What arrived is by the form's own record.

use hands::contract::Stage;
use mac_hands::quirks;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID};

use super::*;

/// These put in text or take some out, whatever has the cursor.
const PUTS: [&str; 5] = ["a", "space", "delete", "cmd+v", "ctrl+y"];
/// In a Mac's text field these do so as well.
const EDITS: [&str; 9] =
    ["ctrl+h", "ctrl+d", "ctrl+k", "ctrl+o", "ctrl+t", "ctrl+y", "ctrl+'", "ctrl+\"", "ctrl+/"];

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// Leave for this key, as if a field that anyone may write in had the cursor. What the platform is told of it is `at`.
fn leave(app: &hands::App, view: &View, key: &str, at: Option<&Control>) -> Result<Permit, String> {
    let mut told = view.clone();
    let taker = told.controls.iter_mut().find(|c| at.map_or(c.label == "Name", |at| c.id == at.id));
    let taker = taker.ok_or("no field")?;
    (taker.secure, taker.label) = (false, "Other".into());
    told.focus = Some(taker.id);
    let case = Case {
        app: app.clone(),
        action: Action::Keys(Chord::parse(key)?, at.cloned()),
        view: &told,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    match Guard::default().judge(&Table::new(who::agent(1), Vec::new()), case, None) {
        Verdict::Go(permit) => Ok(permit),
        no => Err(format!("{key}: {no:?}")),
    }
}

/// The key to this process, past the hands: whether the form's record has it at all.
fn send(pid: u32, code: u16, flags: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), flags);
        CGEvent::post_to_pid(pid as i32, event.as_deref());
    }
}

/// It comes forward though no step of ours asked for it, so it isn't lent.
fn by_itself(pid: u32) {
    // Sooner after a step of ours it would count as our doing, and the hands would send it back.
    pause(4000);
    let mut asked = 0;
    form::wait("the form in front by itself", || {
        if asked % 40 == 0 {
            assert!(quirks::bring_without_windows(pid.into()));
        }
        asked += 1;
        (form::front() == Some(pid) && front::now().app == Some(pid.into())).then_some(())
    });
    pause(300);
}

pub(crate) fn key_without_a_field(s: &dyn Stage) -> Result<(), String> {
    let (h, soon) = (s.hands(), || clock::now() + LONGEST_CALL);
    let app = h.find("Contract").ok_or("the form isn't there")?;
    let view = h.read(&app, Scope::Whole, soon()).map_err(|e| format!("{e:?}"))?;
    let lying = form::lying();
    let theirs = form::front().ok_or("nobody is in front")?;
    let pid = lying.iter().map(|w| w.1).find(|pid| {
        let name = std::process::Command::new("ps").args(["-o", "comm=", "-p", &pid.to_string()]).output();
        name.is_ok_and(|n| String::from_utf8_lossy(&n.stdout).trim().ends_with("/Contract"))
    });
    let pid = pid.ok_or("the form has no window")?;
    let signal = || {
        let done = std::process::Command::new("kill").args(["-INFO", &pid.to_string()]).status();
        assert!(done.unwrap().success());
    };
    // Each of these keys is refused, and the form hears nothing of it.
    let refused = |key: &str, at: Option<&Control>, front: bool, wants: bool| {
        let was = s.told();
        let permit = leave(&app, &view, key, at)?;
        let done = h.act(permit, soon());
        pause(150);
        let right = if wants {
            matches!(done, Err(Trouble::NeedsFront(_)))
        } else {
            matches!(done, Err(Trouble::Cannot(_)))
        };
        let now = s.told().split_off(was.len());
        println!("       {key}, in front {front}: {done:?}, the form was told {now:?}");
        if !now.is_empty() || !right || (form::front() == Some(pid)) != front {
            return Err(format!("{key}, in front {front}: {done:?}, and the form was told {now:?}"));
        }
        Ok(())
    };

    let click = |c: &Control| {
        let table = Table::new(who::agent(1), Vec::new());
        let case = Case {
            app: app.clone(),
            action: Action::Focus(c.clone()),
            view: &view,
            marked: false,
            stood: false,
            gone: &[],
            now: clock::now(),
        };
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
            return Err(format!("no leave to click {}", c.label));
        };
        h.act(permit, soon()).map_err(|e| format!("the cursor into {}: {e:?}", c.label))?;
        form::wait("the cursor in it", || {
            (h.read(&app, Scope::Whole, soon()).ok()?.focus == Some(c.id)).then_some(())
        });
        Ok(())
    };

    // A field with text has the cursor, and the leave says nothing of it. A letter sent past the hands arrives there.
    let name = view.controls.iter().find(|c| c.label == "Name").ok_or("no field for a name")?;
    by_itself(pid);
    click(name)?;
    let was = s.told().len();
    send(pid, 0, CGEventFlags::empty());
    form::wait("a letter in the field", || {
        s.told().split_off(was).iter().any(|t| t.starts_with("Name=")).then_some(())
    });
    for front in [true, false] {
        if !front {
            assert!(quirks::bring_without_windows(theirs.into()));
            form::wait("theirs in front", || (form::front() == Some(theirs)).then_some(()));
        }
        for key in ["a", "delete", "cmd+v"] {
            refused(key, None, front, true)?;
        }
        refused("ctrl+k", None, front, false)?;
    }
    // One that shows what is in it and is a password's all the same, by its name.
    let shown = Control { label: "Password".into(), ..name.clone() };
    for key in EDITS {
        refused(key, Some(&shown), false, false)?;
    }

    let secret = view.controls.iter().find(|c| c.secure).ok_or("no password field")?;
    by_itself(pid);
    click(secret)?;
    for key in EDITS {
        refused(key, Some(secret), true, false)?;
    }
    send(pid, 4, CGEventFlags::MaskControl);
    form::wait("the record to have a change of the password", || {
        s.told().iter().any(|t| t == "Secret changed").then_some(())
    });

    // From here on its window is one view that takes keys. First the app says that its window has the cursor, then nothing at all.
    for (n, says) in ["its window", "nothing"].into_iter().enumerate() {
        signal();
        form::wait("the view that takes keys", || {
            (s.told().iter().filter(|t| *t == "takes keys").count() == n + 1).then_some(())
        });
        assert!(quirks::bring_without_windows(theirs.into()));
        form::wait("theirs in front", || (form::front() == Some(theirs)).then_some(()));
        println!("       it says that {says} has the cursor");
        for key in PUTS {
            refused(key, None, false, true)?;
        }
        by_itself(pid);
        for key in PUTS {
            refused(key, None, true, true)?;
        }
        for key in EDITS.iter().filter(|k| **k != "ctrl+y") {
            refused(key, None, true, false)?;
        }
        // The same way is open to a key that puts in no text, and the form writes down what comes by it.
        let was = s.told().len();
        let done = h.act(leave(&app, &view, "escape", None)?, soon());
        if done.is_err() {
            return Err(format!("escape, while it says that {says} has the cursor: {done:?}"));
        }
        send(pid, 0, CGEventFlags::empty());
        form::wait("Escape by the hands and a letter past them", || {
            let now = s.told().split_off(was);
            ["KEY 53", "KEY 0"].iter().all(|k| now.iter().any(|t| t == k)).then_some(())
        });
    }
    Ok(())
}
