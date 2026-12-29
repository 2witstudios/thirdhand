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

use engine::guard::{Case, Guard, Permit, Verdict};
use engine::rules::{Caller, Level, Whose};
use engine::table::Table;
use hands::contract::Stage;
use hands::{Action, App, Hands, Scope};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, TreeScope_Children, TreeScope_Subtree, UIA_ProcessIdPropertyId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SC_MINIMIZE, SendMessageW, WM_APP, WM_COMMAND, WM_SYSCOMMAND,
};
use windows::core::{HSTRING, w};

mod person;
mod stage;
use person::{
    click, click_beside_the_apps, click_in, kind_in_front, minimised, on_the_taskbar, point_at, run_of,
    shown, switch_to, title_in_front,
};
use stage::{at_full, folder, open, pass, unheard, wait};

fn named(title: &str) -> HWND {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.unwrap()
}

/// The name, the kind and the middle of something on the screen.
type Shown = (String, String, (i32, i32));

/// A click on this window's picture over the taskbar, which comes up as they click on the button of an app with several. If the
/// pictures were there once, a click can bring up nothing. Then they leave the button, and click on it again.
fn click_on_the_preview(form: &stage::Form, title: &str) {
    // SAFETY: an ordinary call on this thread.
    let system: IUIAutomation = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap()
    };
    // All that Windows' own windows but the taskbar and the desktop show.
    let all = || -> windows::core::Result<Vec<Shown>> {
        let mut found = Vec::new();
        // SAFETY: ordinary calls, within the bounds of what they give.
        unsafe {
            let any = system.CreateTrueCondition()?;
            let bar =
                system.ElementFromHandle(FindWindowW(w!("Shell_TrayWnd"), None)?)?.CurrentProcessId()?;
            let own = system.CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(bar))?;
            let windows = system.GetRootElement()?.FindAll(TreeScope_Children, &own)?;
            for window in (0..windows.Length()?).filter_map(|n| windows.GetElement(n).ok()) {
                if ["Shell_TrayWnd", "Progman", "WorkerW"].contains(&&*window.CurrentClassName()?.to_string())
                {
                    continue;
                }
                let inside = window.FindAll(TreeScope_Subtree, &any)?;
                for it in (0..inside.Length()?).filter_map(|n| inside.GetElement(n).ok()) {
                    let r = it.CurrentBoundingRectangle()?;
                    let kind = it.CurrentClassName()?.to_string();
                    found.push((
                        it.CurrentName()?.to_string(),
                        kind,
                        ((r.left + r.right) / 2, (r.top + r.bottom) / 2),
                    ));
                }
            }
        }
        Ok(found)
    };
    let mut seen = Vec::new();
    for tries in 1..=5 {
        point_at(named("Theirs"));
        pass(form, 300);
        click(on_the_taskbar("Contract"));
        let end = form.hands.now() + Duration::from_millis(1500);
        while form.hands.now() < end {
            seen = all().unwrap_or(seen);
            if let Some(it) = seen.iter().find(|it| it.0.starts_with(title)) {
                println!("their click {tries} on the button brought up {:?}", it.0);
                return click(it.2);
            }
        }
    }
    assert!(seen.is_empty(), "no preview of {title}, only {seen:?}");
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

/// Leave to bring an app forward, as the engine gives it for a step that needs that.
fn forward(form: &stage::Form, app: &App) -> Permit {
    let hands = &form.hands;
    let view = hands.read(app, Scope::Visible, hands.now() + Duration::from_secs(2)).unwrap();
    let caller = Caller { agent: Some(Whose::Connection(1)), ..Caller::at(Level::Full) };
    let (action, now) = (Action::Front, hands.now());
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
        let lent = form.hands.act(forward(&form, &app), form.hands.now() + Duration::from_secs(1));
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
