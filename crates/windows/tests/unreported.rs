//! Windows doesn't report every change of the front. An app that comes forward by our doing goes back all the
//! same: `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used, dead_code)]

use std::process::Command;
use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, HWND_MESSAGE,
    PostThreadMessageW, WM_QUIT,
};
use windows::core::w;

mod person;
mod stage;
use person::{click_in, in_front, shown, tap, to_front};
use stage::{Form, at_full, folder, open};

const SAYS: &str = "their key: ";
const HOW: [&str; 2] = ["as ever", "without reports"];

/// The person does something, or an app comes by itself, in a program of its own. What that says.
fn person(does: &str) -> String {
    let me = std::env::current_exe().unwrap();
    let done = Command::new(me)
        .args(["--ignored", "--exact", "--nocapture", "as_the_person"])
        .env("DOES", does)
        .output();
    let done = done.unwrap();
    let says = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(done.status.success(), "{does}: {says}");
    says.lines().filter(|l| l.starts_with(SAYS)).collect()
}

/// Who is in front, and which window there has the keyboard.
fn keys_go_to() -> String {
    let mut there = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: the structure says how large it is. 0 is the thread in front.
    let asked = unsafe { GetGUIThreadInfo(0, &mut there) };
    format!(
        "{:?} in front, active {:?}, focus {:?}, {asked:?}",
        in_front(),
        there.hwndActive,
        there.hwndFocus
    )
}

fn pass(form: &Form, ms: u64) {
    let end = form.hands.now() + Duration::from_millis(ms);
    while form.hands.now() < end {
        std::thread::yield_now();
    }
}

/// Not a test: does what the other asks of the person, and of an app that comes forward by itself.
#[test]
#[ignore = "started by the other"]
fn as_the_person() {
    let Ok(does) = std::env::var("DOES") else { return };
    let Some((what, run)) = does.split_once(' ') else { return };
    match what {
        "clicks" => click_in(shown(run.parse().unwrap())),
        "types" => {
            let before = keys_go_to();
            tap(VK_A);
            println!("\n{SAYS}{before}; just after it {}", keys_go_to());
        }
        // Whoever sent the last input may come forward, and Shift calls no app.
        _ => {
            tap(VK_SHIFT);
            assert!(to_front(shown(run.parse().unwrap())), "Windows let no app come forward");
        }
    }
}

/// Ends the thread that hears of the front, and of what the person does. It is this program's.
fn deafen() {
    // SAFETY: the name outlives the call, and the message carries nothing.
    unsafe {
        let mut last = None;
        loop {
            let ears = FindWindowExW(Some(HWND_MESSAGE), last, w!("thirdhand ears"), None).unwrap();
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(ears, Some(&mut pid));
            if pid == std::process::id() {
                return PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)).unwrap();
            }
            last = Some(ears);
        }
    }
}

/// After a step has made its window the active one in its own view, Windows says nothing when an app comes
/// forward. So the record isn't asked here while the app is in front: asking reads the system.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_goes_back_though_nothing_reports_it() {
    let Some(how) = std::env::var("HOW").ok() else {
        for how in HOW {
            let me = std::env::current_exe().unwrap();
            let name = "an_app_goes_back_though_nothing_reports_it";
            let args = ["--ignored", "--exact", "--nocapture", name];
            let done = Command::new(me).args(args).env("HOW", how).output().unwrap();
            println!("{}", String::from_utf8_lossy(&done.stdout));
            assert!(done.status.success(), "{how}: {}", String::from_utf8_lossy(&done.stderr));
        }
        return;
    };
    let folder = folder("unreported");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let step =
        || engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }])).text;
    let typed = || std::fs::read_to_string(folder.join("someone.txt")).unwrap_or_default().lines().count();
    let mut wrong = Vec::new();
    for round in 0..5 {
        person(&format!("clicks {theirs}"));
        pass(&form, 1100);
        println!("{}", step());
        pass(&form, 300);
        if how == HOW[1] && round == 0 {
            deafen();
        }
        println!("{}", step());
        let comes = std::thread::spawn(move || person(&format!("comes {other}")));
        // That it came, that program has seen: it can be gone again before this looks.
        let (began, mut came, mut there) = (form.hands.now(), None, Duration::ZERO);
        while form.hands.now() < began + Duration::from_secs(2) {
            let (now, is) = (form.hands.now(), in_front() == Some(other));
            came = came.or(is.then_some(now));
            if is {
                there = now.since(came.unwrap());
            }
            std::thread::yield_now();
        }
        comes.join().unwrap();
        let before = typed();
        let says = person("types something");
        let sent = form.hands.now();
        while typed() == before && form.hands.now() < sent + Duration::from_secs(2) {
            std::thread::yield_now();
        }
        let took = form.hands.now().since(sent);
        let arrived = took < Duration::from_millis(200);
        println!("{how}: it was there for {there:?}, their key arrived: {arrived}, after {took:?}");
        if !arrived {
            println!("{theirs} is theirs, {other} the other. {says}; now {}", keys_go_to());
        }
        if there > Duration::from_millis(150) || !arrived {
            wrong.push((round, there, arrived));
        }
    }
    assert!(wrong.is_empty(), "{how}: {wrong:?}");
}
