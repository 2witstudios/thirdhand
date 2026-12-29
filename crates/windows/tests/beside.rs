//! The person comes to a window of the app that the agent has just worked in, and not to the one it worked in. If that one
//! comes forward by itself, theirs comes back. If they went there, it stays. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Eight faults that must turn it red, in `src/beside.rs` but for the seventh:
//! - `came` does nothing.
//! - `back` never asks whether they went there.
//! - It doesn't wait for a click that isn't heard yet.
//! - What they opened on the way, as the taskbar, isn't noted.
//! - `back` doesn't ask whether they have minimised theirs.
//! - `back` doesn't ask whose the front is.
//! - `clicked` in `src/choice.rs` keeps the window of the taskbar's preview.
//! - `back` compares the windows themselves, and not by `claim::number`.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Accessibility::{CUIAutomation8, IUIAutomation};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowRect, SC_MINIMIZE, SendMessageW, WM_APP, WM_COMMAND, WM_SYSCOMMAND,
};
use windows::core::{HSTRING, w};

mod person;
mod stage;
use person::{
    click, click_beside_the_apps, click_in, kind_in_front, minimised, on_the_taskbar, run_of, shown,
    switch_to, title_in_front,
};
use stage::{at_full, folder, open, pass, unheard, wait};

fn named(title: &str) -> HWND {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.unwrap()
}

/// A click on this window's picture over the taskbar, which comes up as they click on the button of an app with several.
fn click_on_the_preview(form: &stage::Form, title: &str) {
    let button = on_the_taskbar("Contract");
    click(button);
    let (mut bar, mut seen) = (RECT::default(), std::collections::BTreeSet::new());
    // SAFETY: ordinary calls on this thread, and a rectangle that lives here.
    let system: IUIAutomation = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        GetWindowRect(FindWindowW(w!("Shell_TrayWnd"), None).unwrap(), &mut bar).unwrap();
        CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap()
    };
    let end = form.hands.now() + Duration::from_secs(5);
    while form.hands.now() < end {
        for (over, beside) in (1..8).flat_map(|y| (-8..=8).map(move |x| (y * 25, x * 40))) {
            let spot = POINT { x: button.0 + beside, y: bar.top - over };
            // SAFETY: ordinary calls.
            let there = unsafe {
                system.ElementFromPoint(spot).and_then(|e| Ok((e.CurrentName()?, e.CurrentClassName()?)))
            };
            let Ok((name, class)) = there else { continue };
            if name.to_string().starts_with(title) && !class.to_string().starts_with("ContractForm") {
                println!("a click on {name:?}, a {class:?}, {over} over the taskbar");
                return click((spot.x, spot.y));
            }
            seen.insert(format!("{name:?}, a {class:?}"));
        }
    }
    assert!(seen.is_empty(), "no preview of {title} over the taskbar, only {seen:?}");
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
            "by its preview" => click_on_the_preview(&form, "Contract"),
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

/// They click in the window that a dialog of its own has switched off, and Windows brings up the dialog for that.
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
    for round in 0..5 {
        switch_to(elsewhere);
        wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
        pass(&form, 1300);
        let text = serde_json::json!([{ "do": "type", "target": "Dialog", "text": format!("a{round}") }]);
        let said = engine.act(&call, "Contract", &text).text;
        assert!(said.contains(&format!("= \"a{round}\"")), "it wasn't done, so this shows nothing: {said}");
        click_in(own);
        wait(&form.hands, "their window of the app", || title_in_front() == "Theirs");
        pass(&form, 300);
        click_in(owner);
        wait(&form.hands, "the dialog over the window they clicked in", || title_in_front() == "Dialog");
        pass(&form, 500);
        println!("{round}, a click behind the dialog: {:?} is in front", title_in_front());
        assert_eq!(title_in_front(), "Dialog", "round {round}");
    }
}

/// While the front is lent, the app brings up its other window and then this one again. That is its own doing, or the agent's.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_lent_app_orders_its_own_windows() {
    let folder = folder("lent");
    let form = open(&folder, 0, "two");
    let elsewhere = shown(form.front().unwrap());
    let (engine, call) = at_full();
    for round in 0..5 {
        switch_to(elsewhere);
        wait(&form.hands, "another app", || form.front() == run_of(elsewhere));
        pass(&form, 1300);
        let steps = serde_json::json!([
            { "do": "type", "target": "Name", "text": format!("a{round}") }, { "do": "front" },
            { "do": "wait", "target": "what never comes", "seconds": 2 },
        ]);
        let came = std::thread::scope(|s| {
            let app = s.spawn(|| {
                let until = |title| {
                    (0..300).any(|_| {
                        std::thread::park_timeout(Duration::from_millis(5));
                        title_in_front() == title
                    })
                };
                let mut all = vec![until("Contract")];
                for title in ["Theirs", "Contract"] {
                    // SAFETY: a window of the test's form, and a message without content.
                    unsafe { SendMessageW(named(title), WM_APP, None, None) };
                    all.push(until(title));
                }
                std::thread::park_timeout(Duration::from_millis(200));
                (all, title_in_front())
            });
            engine.act(&call, "Contract", &steps);
            app.join().unwrap()
        });
        println!("{round}, lent: {came:?}");
        assert_eq!(came, (vec![true; 3], "Contract".to_owned()), "round {round}");
    }
}
