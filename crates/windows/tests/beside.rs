//! The person comes to a window of the app that the agent has just worked in, and not to the one it worked in. If that one
//! comes forward by itself, theirs comes back. If they went there, it stays. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Four faults of `src/beside.rs` that must turn it red:
//! - `came` does nothing.
//! - `back` never asks whether they went there.
//! - It doesn't wait for a click that isn't heard yet.
//! - What they opened on the way, as the taskbar, isn't noted.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_APP};
use windows::core::{HSTRING, w};

mod person;
mod stage;
use person::{click_beside_the_apps, click_in, kind_in_front, run_of, shown, switch_to, title_in_front};
use stage::{at_full, folder, open, pass, unheard, wait};

fn named(title: &str) -> HWND {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.unwrap()
}

#[test]
#[ignore = "opens windows and takes the front"]
fn theirs_comes_back_unless_they_went_there() {
    let folder = folder("beside");
    let form = open(&folder, 0, "two");
    let (elsewhere, agents, own) = (shown(form.front().unwrap()), named("Contract"), named("Theirs"));
    let (engine, call) = at_full();
    let mut wrong = Vec::new();
    for round in 0..20 {
        let how = ["by itself", "a click", "a click heard late", "by the taskbar"][round % 4];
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
        if is != right {
            wrong.push((round, how, is));
        }
    }
    assert!(wrong.is_empty(), "the wrong window is in front: {wrong:?}");
}
