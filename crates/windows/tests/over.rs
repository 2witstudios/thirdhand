//! Nothing comes to lie over the person's window when a field of a dialog gets the focus: not the dialog, and not the window
//! it belongs to. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GW_HWNDPREV, GetWindow, SendMessageW, WM_APP};
use windows::core::w;

mod person;
mod stage;
use person::{shown, switch_to};
use stage::{at_full, folder, open, wait};

/// What the form opens its dialog by (`tests/form/moves.rs`).
const DIALOG: u32 = WM_APP + 2;

/// Somebody else started the app, and none of its windows was ever the active one.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_field_of_a_dialog_brings_nothing_over_theirs() {
    let folder = folder("over");
    let (engine, call) = at_full();
    let mut wrong = Vec::new();
    for round in 0..9 {
        // Of two dialogs the second lies on top.
        let (two, label) = [(false, "Nickname"), (true, "Motto"), (true, "Nickname")][round % 3];
        let form = open(&folder, round, "form");
        let theirs = shown(form.front().unwrap());
        let owner = shown(form.hands.find("Contract").unwrap().run);
        let mut all = vec![("their owner", owner)];
        for (n, title) in [w!("Dialog"), w!("Tools")].into_iter().enumerate().take(1 + usize::from(two)) {
            // SAFETY: a message with a number, and names that outlive the call. The dialog is there once the first is back.
            let dialog = unsafe {
                SendMessageW(owner, DIALOG, Some(WPARAM(n)), None);
                FindWindowW(w!("ContractDialog"), title).unwrap()
            };
            all.push((["the first dialog", "the second"][n], dialog));
        }
        let over = || -> Vec<&str> {
            // SAFETY: takes a handle.
            let above = |h: &HWND| unsafe { GetWindow(*h, GW_HWNDPREV) }.ok();
            let there: Vec<_> = std::iter::successors(Some(theirs), above).collect();
            all.iter().filter(|w| there.contains(&w.1)).map(|w| w.0).collect()
        };
        // They opened over theirs, and they go on in their own.
        wait(&form.hands, "their window on top", || {
            switch_to(theirs);
            over().is_empty()
        });
        let text = serde_json::json!([{ "do": "type", "target": label, "text": "Ada" }]);
        let done = engine.act(&call, "Contract", &text).text;
        let end = form.hands.now() + Duration::from_millis(500);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
        let over = over();
        println!("{round}, two {two}, in {label}: over theirs {over:?}: {done}");
        assert!(done.contains("= \"Ada"), "it wasn't done, so this shows nothing: {done}");
        if !over.is_empty() {
            wrong.push((round, two, label, over));
        }
    }
    assert!(wrong.is_empty(), "over their window: {wrong:?}");
}
