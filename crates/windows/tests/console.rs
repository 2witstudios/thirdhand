//! An app comes in front for a step also while the person works in an older console, whose window Windows says is that of the program in it:
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::time::Duration;

use hands::Hands;
use serde_json::json;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PWSTR, w};

mod person;
mod stage;
use person::{click, tap};
use stage::{at_full, folder, open, pass, wait};

/// Ends it, also when the test fails.
struct Console(PROCESS_INFORMATION);

impl Console {
    /// By its name, as Windows may show others in its newer terminal. Without the test's own pipes: with them it is a terminal for
    /// a pipe, and its window goes again at once. The standard library always hands them on.
    fn open() -> Console {
        let mut line: Vec<u16> = "conhost.exe cmd.exe /k\0".encode_utf16().collect();
        let start = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let (mut made, line) = (PROCESS_INFORMATION::default(), Some(PWSTR(line.as_mut_ptr())));
        let none = PROCESS_CREATION_FLAGS(0);
        // SAFETY: the line and both records live here, and the line ends with a zero.
        unsafe { CreateProcessW(None, line, None, None, false, none, None, None, &start, &mut made) }
            .unwrap();
        Console(made)
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        // SAFETY: both handles are ours, and nobody uses them after this.
        unsafe {
            let _ = TerminateProcess(self.0.hProcess, 1);
            let _ = CloseHandle(self.0.hThread);
            let _ = CloseHandle(self.0.hProcess);
        }
    }
}

/// The one older console that can be seen.
fn console() -> Option<HWND> {
    let mut last = None;
    // SAFETY: the name outlives the call.
    while let Ok(next) = unsafe { FindWindowExW(None, last, w!("ConsoleWindowClass"), None) } {
        // SAFETY: both take a handle.
        if unsafe { IsWindowVisible(next).as_bool() && !IsIconic(next).as_bool() } {
            return Some(next);
        }
        last = Some(next);
    }
    None
}

fn front() -> HWND {
    // SAFETY: takes nothing.
    unsafe { GetForegroundWindow() }
}

/// Not a test: clicks on the console's title and touches a key, as a program of its own. Done from the other test it would be thirdhand
/// that may bring windows forward.
#[test]
#[ignore = "started by the other"]
fn as_the_person() {
    if std::env::var_os("DOES").is_none() {
        return;
    }
    let mut place = RECT::default();
    // SAFETY: the rectangle lives here.
    unsafe { GetWindowRect(console().unwrap(), &mut place) }.unwrap();
    click((place.left + 200, place.top + 12));
    let hands = windows_hands::Windows::new();
    wait(&hands, "the console they clicked", || Some(front()) == console());
    tap(VK_SHIFT);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_comes_in_front_of_an_older_console() {
    let folder = folder("console");
    let (engine, call) = at_full();
    let form = open(&folder, 0, "form");
    assert_eq!(console(), None, "another console is there");
    let _theirs = Console::open();
    wait(&form.hands, "the console", || console().is_some());
    let theirs = console().unwrap();
    // SAFETY: takes a handle and numbers.
    unsafe { SetWindowPos(theirs, None, 40, 40, 900, 500, SWP_NOZORDER) }.unwrap();
    let mut wrong = Vec::new();
    for round in 0..6 {
        let me = std::env::current_exe().unwrap();
        let done = Command::new(me).args(["--ignored", "--exact", "as_the_person"]).env("DOES", "1").output();
        let done = done.unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
        wait(&form.hands, "the console in front", || front() == theirs);
        assert!(!person::may_come_forward(), "the person clicked, and it is thirdhand that may come forward");
        // The step waits for a pause of theirs by itself; this is only so that it needn't.
        pass(&form, 2500);
        let out = engine.act(&call, "Contract", &json!([{ "do": "front" }])).text;
        println!("{round}: {out}");
        if !out.contains("confirmed: front") {
            wrong.push((round, out));
        }
        let end = form.hands.now() + Duration::from_secs(3);
        while front() != theirs && form.hands.now() < end {
            std::thread::yield_now();
        }
        assert_eq!(front(), theirs, "{round}: the console didn't get the front back");
    }
    assert!(wrong.is_empty(), "it didn't come: {wrong:?}");
}
