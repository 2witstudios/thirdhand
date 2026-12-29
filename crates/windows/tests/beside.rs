//! The person comes to a window of the app that the agent has just worked in, and not to the one it worked in. If that one
//! comes forward by itself, theirs comes back. If they went there, it stays. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Eight faults that must turn it red, all in `src/beside.rs`:
//! - `came` does nothing.
//! - `back` never asks whether they went there.
//! - It doesn't wait for a click that isn't heard yet.
//! - What they opened on the way, as the taskbar or the previews over it, isn't noted.
//! - `back` doesn't ask whether they have minimised theirs.
//! - `back` doesn't ask whose the front is.
//! - `back` compares the windows themselves, and not by `claim::number`.
//! - It does that also for a window that can be used.
//!
//! And one in `src/focus.rs`: `window` doesn't ask once more right before it takes the focus.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use engine::guard::{Case, Guard, Permit, Verdict};
use engine::rules::{Caller, Level, Whose};
use engine::table::Table;
use engine::view::View;
use hands::contract::Stage;
use hands::{Action, App, Hands, Scope};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
    VK_Q,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GWLP_HWNDPARENT, GetSystemMetrics, SC_MINIMIZE, SM_CXSCREEN, SM_CYSCREEN, SendMessageW,
    SetWindowLongPtrW, WM_APP, WM_COMMAND, WM_SYSCOMMAND,
};
use windows::core::{HSTRING, w};

mod person;
#[allow(dead_code)]
mod scene;
mod stage;
use person::{
    click, click_beside_the_apps, click_in, kind_in_front, minimised, on_the_taskbar, run_of, shown,
    switch_to, title_in_front,
};
use scene::text;
use stage::{at_full, folder, open, pass, unheard, wait};

fn named(title: &str) -> HWND {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.unwrap()
}

/// The mouse goes there, as a hand moves it. The taskbar doesn't notice a pointer that is only set to a place.
fn moves_to((x, y): (i32, i32)) {
    // SAFETY: takes numbers.
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let in_full = |at: i32, of: i32| (at * 65536 + 32768) / of;
    let how = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE;
    let mi = MOUSEINPUT { dx: in_full(x, width), dy: in_full(y, height), dwFlags: how, ..Default::default() };
    // SAFETY: passed with its size.
    unsafe {
        SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }], size_of::<INPUT>() as i32)
    };
}

/// A click on the picture of "Contract" over the taskbar. The pictures come up as they point at the button of an app, and no
/// window comes to the front before they click: side by side over its middle, 213 wide, the window opened last on the right. UI Automation
/// names them only the first time ([run](https://github.com/2witstudios/thirdhand/actions/runs/52519840152)), so this goes by the place.
fn click_on_the_preview(form: &stage::Form) {
    let (x, y) = on_the_taskbar("Contract");
    moves_to((x + 60, y - 200));
    pass(form, 300);
    for left in (0..60).rev() {
        moves_to((x + left, y - left));
        pass(form, 5);
    }
    person::moving(|| pass(form, 1000));
    assert_eq!(kind_in_front(), "ContractForm", "it isn't as when they only point");
    click((x + 107, y - 70));
}

#[test]
#[ignore = "opens windows and takes the front"]
fn theirs_comes_back_unless_they_went_there() {
    let folder = folder("beside");
    let form = open(&folder, 0, "two");
    let (elsewhere, agents, own) = (shown(form.front().unwrap()), named("Contract"), named("Theirs"));
    let (engine, call) = at_full();
    let mut wrong = Vec::new();
    for round in 0..30 {
        let hows =
            ["by itself", "a click", "a click heard late", "by the taskbar", "by its preview", "minimised"];
        let how = hows[round % hows.len()];
        // On Server 2025 the taskbar keeps the front, and then only a click takes it for sure.
        if kind_in_front() == "Shell_TrayWnd" {
            click_in(elsewhere);
        }
        switch_to(elsewhere);
        wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
        pass(&form, 1300);
        let text = serde_json::json!([{ "do": "type", "target": "Name", "text": format!("a{round}") }]);
        let said = engine.act(&call, "Contract", &text).text;
        assert!(said.contains(&format!("= \"a{round}\"")), "it wasn't done, so this shows nothing: {said}");
        click_in(own);
        wait(&form.hands, "their window of the app", || title_in_front() == "Theirs");
        pass(&form, 300);
        assert_eq!(title_in_front(), "Theirs", "it doesn't stay, so this shows nothing");
        let clicks = || {
            click_in(agents);
            wait(&form.hands, "the window they clicked in", || title_in_front() == "Contract");
            // Whoever asks who is in front can see it before the click is heard.
            form.hands.person();
            pass(&form, 30);
        };
        match how {
            // SAFETY: a window of the test's form, and a message without content.
            "by itself" => drop(unsafe { SendMessageW(agents, WM_APP, None, None) }),
            "by its preview" => click_on_the_preview(&form),
            // SAFETY: as above.
            "minimised" => unsafe {
                SendMessageW(own, WM_SYSCOMMAND, Some(WPARAM(SC_MINIMIZE as usize)), Some(LPARAM(0)));
                SendMessageW(agents, WM_APP, None, None);
            },
            "a click" => clicks(),
            "a click heard late" => unheard(&form.hands, clicks),
            _ => {
                click_beside_the_apps();
                wait(&form.hands, "the taskbar", || kind_in_front() == "Shell_TrayWnd");
                pass(&form, 100);
                switch_to(agents);
            }
        }
        pass(&form, 500);
        let (is, right) = (title_in_front(), if how == "by itself" { "Theirs" } else { "Contract" });
        println!("{round}, {how}: {is:?} is in front");
        if is != right || minimised(own) != (how == "minimised") {
            wrong.push((round, how, is));
        }
        person::put_back(own);
    }
    assert!(wrong.is_empty(), "the wrong window is in front: {wrong:?}");
}

/// They click in the window that a dialog of its own has switched off, and Windows brings up the dialog for that. In the other
/// rounds the dialog comes by itself, as they are in another window of that one's which can be used: then theirs comes back.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_click_behind_a_dialog_brings_it_up_for_good() {
    let folder = folder("dialog");
    let form = open(&folder, 0, "two");
    let (elsewhere, owner, own) = (shown(form.front().unwrap()), named("Contract"), named("Theirs"));
    let (engine, call) = at_full();
    switch_to(owner);
    wait(&form.hands, "the app", || title_in_front() == "Contract");
    // SAFETY: a window of the test's form, and the number of its button "Opens a dialog".
    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(4)), None) };
    wait(&form.hands, "its dialog", || title_in_front() == "Dialog");
    // SAFETY: as above.
    let _ = unsafe { EnableWindow(owner, false) };
    for round in 0..10 {
        let by_itself = round > 4;
        if round == 5 {
            // Only now: with two windows that belong to the one they click in, Windows may bring up either.
            // SAFETY: as above.
            unsafe { SetWindowLongPtrW(own, GWLP_HWNDPARENT, owner.0 as isize) };
        }
        switch_to(elsewhere);
        wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
        pass(&form, 1300);
        let text = serde_json::json!([{ "do": "type", "target": "Dialog", "text": format!("a{round}") }]);
        let said = engine.act(&call, "Contract", &text).text;
        assert!(said.contains(&format!("= \"a{round}\"")), "it wasn't done, so this shows nothing: {said}");
        click_in(own);
        wait(&form.hands, "their window of the app", || title_in_front() == "Theirs");
        pass(&form, 300);
        if by_itself {
            // SAFETY: a window of the test's form, and a message without content.
            unsafe { SendMessageW(named("Dialog"), WM_APP, None, None) };
        } else {
            click_in(owner);
            wait(&form.hands, "the dialog over the window they clicked in", || title_in_front() == "Dialog");
        }
        pass(&form, 500);
        println!(
            "{round}, the dialog comes {}: {:?} is in front",
            if by_itself { "by itself" } else { "for a click behind it" },
            title_in_front()
        );
        assert_eq!(title_in_front(), if by_itself { "Theirs" } else { "Dialog" }, "round {round}");
    }
}

/// Leave to do this in an app, as the engine gives it for a step.
fn leave(form: &stage::Form, app: &App, does: impl FnOnce(&View) -> Action) -> Permit {
    let hands = &form.hands;
    let view = hands.read(app, Scope::Visible, hands.now() + Duration::from_secs(2)).unwrap();
    let caller = Caller { agent: Some(Whose::Connection(1)), ..Caller::at(Level::Full) };
    let (action, now) = (does(&view), hands.now());
    let case = Case { app: app.clone(), action, view: &view, gone: &[], marked: false, stood: false, now };
    let judged = Guard::default().judge(&Table::new(caller, Vec::new()), case, None);
    let Verdict::Go(permit) = judged else { unreachable!("{judged:?}") };
    permit
}

/// While the front is lent, the app brings up its other window and then this one again. That is its own doing, or the agent's.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_lent_app_orders_its_own_windows() {
    let folder = folder("lent");
    let form = open(&folder, 0, "two");
    let (elsewhere, app) = (shown(form.front().unwrap()), form.hands.find("Contract").unwrap());
    let (engine, call) = at_full();
    let comes = |title: &str| {
        wait(&form.hands, title, || title_in_front() == title);
        pass(&form, 200);
        assert_eq!(title_in_front(), title, "it doesn't stay in front");
    };
    for round in 0..5 {
        switch_to(elsewhere);
        wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
        pass(&form, 1300);
        let text = serde_json::json!([{ "do": "type", "target": "Name", "text": format!("a{round}") }]);
        let said = engine.act(&call, "Contract", &text).text;
        assert!(said.contains(&format!("= \"a{round}\"")), "it wasn't done, so this shows nothing: {said}");
        let lent =
            form.hands.act(leave(&form, &app, |_| Action::Front), form.hands.now() + Duration::from_secs(1));
        assert!(lent.is_ok(), "{lent:?}");
        comes("Contract");
        for title in ["Theirs", "Contract"] {
            // SAFETY: a window of the test's form, and a message without content.
            unsafe { SendMessageW(named(title), WM_APP, None, None) };
            comes(title);
        }
        form.hands.give_back();
        wait(&form.hands, "their app", || form.front() == run_of(elsewhere));
        println!("{round}, lent: it stayed as the app ordered it");
    }
}

/// Their click is just bringing the app forward as a field in its other window is about to get the focus. Asked for in the middle of
/// that, Windows leaves nothing in front, and what they type goes nowhere until they click again. In every fourth round no step is done.
#[test]
#[ignore = "opens windows and takes the front"]
fn their_click_goes_before_the_focus() {
    let folder = folder("focus");
    let form = open(&folder, 0, "two");
    let (elsewhere, app) = (shown(form.front().unwrap()), form.hands.find("Contract").unwrap());
    let own = named("Theirs");
    let mut wrong = Vec::new();
    let whens = [
        (0x21, "MOUSEACTIVATE"),
        (0x46, "WINDOWPOSCHANGING"),
        (0x47, "WINDOWPOSCHANGED"),
        (0x86, "NCACTIVATE"),
        (0x1C, "ACTIVATEAPP"),
        (0x06, "ACTIVATE"),
        (0x84, "NCHITTEST"),
        (0x07, "SETFOCUS"),
        (0x08, "KILLFOCUS"),
        (0, "nothing"),
    ];
    for round in 0..480u32 {
        let (when, name) = whens[round as usize / 48];
        switch_to(elsewhere);
        wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
        pass(&form, 300);
        let permit = leave(&form, &app, |view| {
            let name = view.controls.iter().find(|c| c.label == "Name").unwrap();
            Action::Write(name.clone(), format!("a{round}"))
        });
        let before = ["Theirs", "Contract"].map(text);
        // It takes the hands some milliseconds until they ask for the focus, and the click comes at each of them in turn. The app is
        // busy just then, as else it comes forward at once, and Windows seldom has the time to go wrong.
        let (later, alone) = (Duration::from_micros(150) * (round % 48), round % 12 == 11);
        // SAFETY: a window of the test's form, and a number.
        unsafe { SendMessageW(own, WM_APP + 3, Some(WPARAM(when)), None) };
        let since = form.hands.now();
        let did = std::thread::scope(|s| {
            let does = (!alone).then(|| s.spawn(|| form.hands.act(permit, since + Duration::from_secs(1))));
            while form.hands.now().since(since) < later {
                std::hint::spin_loop();
            }
            click_in(own);
            does.map(|does| does.join().unwrap())
        });
        pass(&form, 300);
        person::tap(VK_Q);
        pass(&form, 100);
        let (now, front) = (["Theirs", "Contract"].map(text), title_in_front());
        let letter = |n: usize| now[n].matches('q').count() > before[n].matches('q').count();
        let went = if letter(0) {
            "their field"
        } else if letter(1) {
            "the agent's field"
        } else {
            "nowhere"
        };
        let wrote = now[1].replace('q', "") == format!("a{round}");
        println!(
            "{name} {round}, {later:?} after the step began: the letter went to {went}, {front:?} is in front, {did:?}, written {wrote}"
        );
        if went != "their field" || !alone && !wrote {
            wrong.push((round, went, wrote));
        }
    }
    assert!(wrong.is_empty(), "the letter went elsewhere, or the step did nothing: {wrong:?}");
}

/// Without thirdhand: they click, and so long after it a thread of ours is joined to the app's and asks for the focus in its other window.
#[test]
#[ignore = "opens windows and takes the front"]
fn when_the_front_is_lost() {
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let folder = folder("when");
    let form = open(&folder, 0, "two");
    let elsewhere = shown(form.front().unwrap());
    let own = named("Theirs");
    // SAFETY: a window's thread.
    let thread = |w: HWND| unsafe { GetWindowThreadProcessId(w, None) };
    let threads = [own, elsewhere]
        .map(|w| unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, thread(w)) }.unwrap().0 as isize);
    let handle = |n: usize| windows::Win32::Foundation::HANDLE(threads[n] as _);
    let (theirs, app) = (own.0 as isize, thread(own));
    let front = || unsafe { GetForegroundWindow() }.0 as isize;
    for hold in ["nobody", "the app", "their other app", "both"] {
        for wait_us in [0u64, 50, 100, 200, 300, 500, 700, 1000, 1500, 2000, 3000, 5000, 8000, 99999] {
            let (mut lost, mut gone, mut took, mut at_join) = (0, Vec::new(), Vec::new(), Vec::new());
            for _ in 0..8 {
                switch_to(elsewhere);
                wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
                // The agent's window is the active one of the app, as after a step.
                pass(&form, 60);
                let held: &[usize] = match hold {
                    "the app" => &[0],
                    "their other app" => &[1],
                    "both" => &[0, 1],
                    _ => &[],
                };
                for n in held {
                    unsafe { SuspendThread(handle(*n)) };
                }
                let since = form.hands.now();
                click_in(own);
                let clicked = form.hands.now();
                std::thread::scope(|s| {
                    let eyes = s.spawn(|| {
                        let (mut none, mut there) = (None, None);
                        while form.hands.now().since(since) < Duration::from_millis(60) {
                            let f = front();
                            if f == 0 && none.is_none() {
                                none = Some(form.hands.now().since(clicked));
                            }
                            if f == theirs && there.is_none() {
                                there = Some(form.hands.now().since(clicked));
                            }
                        }
                        (none, there)
                    });
                    let does = (wait_us < 99999).then(|| {
                        s.spawn(|| {
                            while form.hands.now().since(clicked) < Duration::from_micros(wait_us) {
                                std::hint::spin_loop();
                            }
                            let at = front();
                            // SAFETY: numbers and a handle.
                            unsafe {
                                let me = GetCurrentThreadId();
                                let _ = AttachThreadInput(me, app, true);
                                let _ = SetFocus(Some(HWND(agents_of() as _)));
                                let _ = AttachThreadInput(me, app, false);
                            }
                            (at, form.hands.now().since(clicked))
                        })
                    });
                    if !held.is_empty() {
                        pass(&form, 15);
                        for n in held {
                            unsafe { ResumeThread(handle(*n)) };
                        }
                    }
                    if let Some(does) = does {
                        let (at, end) = does.join().unwrap();
                        at_join.push(if at == 0 {
                            "nothing"
                        } else if at == elsewhere.0 as isize {
                            "elsewhere"
                        } else if at == theirs {
                            "theirs"
                        } else {
                            "other"
                        });
                        took.push(end.as_micros() as u64);
                    }
                    let (none, there) = eyes.join().unwrap();
                    gone.push((none.map(|d| d.as_micros() as u64), there.map(|d| d.as_micros() as u64)));
                });
                pass(&form, 100);
                lost += usize::from(front() == 0);
            }
            println!(
                "WHEN held {hold}, joined {wait_us} us after the click: nothing in front at the end {lost} of 8; in front at the join {at_join:?}; done after {took:?}; nothing/theirs came {gone:?}"
            );
        }
    }
}

fn agents_of() -> isize {
    scene::field("Contract").0 as isize
}
