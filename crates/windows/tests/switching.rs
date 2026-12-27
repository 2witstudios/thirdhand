//! Measuring: what keeps the person from switching while steps go on.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout, clippy::undocumented_unsafe_blocks)]
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use engine::{Call, Engine, Limits};
use hands::contract::Stage;
use hands::{Hands, Scope};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;
use windows_hands::Windows;

mod person;
mod stage;
use person::{click_in, in_front, kind_in_front, press, shown, switch_to};
use stage::{Nobody, open, wait};

fn us(h: &Windows) -> u128 { h.now().0.as_micros() }
fn pass(h: &Windows, ms: u64) {
    let end = h.now() + Duration::from_millis(ms);
    while h.now() < end { std::thread::park_timeout(Duration::from_millis(1)); }
}
fn wait_ms(h: &Windows, ms: u64, done: impl Fn() -> bool) -> bool {
    let end = h.now() + Duration::from_millis(ms);
    while h.now() < end { if done() { return true } std::thread::park_timeout(Duration::from_millis(1)); }
    done()
}
fn run_as(test: &str, env: &[(&str, &str)]) -> Command {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--ignored", "--exact", "--nocapture", test]);
    for (k, v) in env { c.env(k, v); }
    c
}
fn person(does: &str) -> String {
    let out = run_as("as_the_person", &[("DOES", does)]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}
/// The middle of an app's button on the taskbar.
fn on_the_taskbar(name: &str) -> Option<POINT> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        let bar = a.ElementFromHandle(FindWindowW(w!("Shell_TrayWnd"), None).ok()?).ok()?;
        let button = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
        let all = bar.FindAll(TreeScope_Descendants, &button).ok()?;
        for i in 0..all.Length().ok()? {
            let e = all.GetElement(i).ok()?;
            let n = e.CurrentName().unwrap_or_default().to_string();
            if n.starts_with(name) {
                let r = e.CurrentBoundingRectangle().ok()?;
                return Some(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
            }
            println!("button {n:?}");
        }
        None
    }
}
fn tap(key: VIRTUAL_KEY) { press(key, false); press(key, true); }

#[test]
#[ignore = "started by the others"]
fn as_the_person() {
    let Ok(does) = std::env::var("DOES") else { return };
    let words: Vec<&str> = does.split(' ').collect();
    let run = |n: usize| words[n].parse::<u64>().unwrap();
    let h = Windows::new();
    let list = || kind_in_front() == "XamlExplorerHostIslandWindow";
    match words[0] {
        "scene" => {
            click_in(shown(run(1)));
            wait(&h, "clicked", || in_front() == Some(run(1)));
            wait(&h, "other", || { switch_to(shown(run(2))); in_front() == Some(run(2)) });
            pass(&h, 100);
        }
        "alt" => {
            press(VK_MENU, false);
            tap(VK_TAB);
            let up = wait_ms(&h, 3000, list);
            press(VK_MENU, true);
            println!("DID {} list {up}", us(&h));
        }
        "win" => {
            press(VK_LWIN, false);
            tap(VK_TAB);
            press(VK_LWIN, true);
            let up = wait_ms(&h, 3000, list);
            pass(&h, 700);
            tap(VK_RIGHT);
            pass(&h, 100);
            tap(VK_RETURN);
            println!("DID {} list {up}", us(&h));
        }
        "bar" => {
            let spot = on_the_taskbar(words[1]);
            if let Some(p) = spot {
                let mut old = POINT::default();
                unsafe { let _ = GetCursorPos(&mut old); SetCursorPos(p.x, p.y).unwrap(); }
                pass(&h, 50);
                let one = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
                unsafe { SendInput(&[one(MOUSEEVENTF_LEFTDOWN), one(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32) };
            }
            println!("DID {} list {}", us(&h), spot.is_some());
        }
        "leave" => { tap(VK_ESCAPE); pass(&h, 400); }
        "tidies" => person::put_away(),
        other => panic!("{other}"),
    }
}

/// Steps without a break.
#[test]
#[ignore = "started by measure"]
fn works() {
    let Ok(how) = std::env::var("WORKS") else { return };
    let h = Windows::new();
    let app = h.find("Contract").unwrap();
    let box_ = unsafe { FindWindowExW(Some(shown(app.run)), None, w!("Button"), w!("News")) }.unwrap();
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    let step = || engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
    if how == "idle" { step(); }
    loop {
        match how.as_str() {
            "idle" => std::thread::park_timeout(Duration::from_secs(1)),
            "reads" => { let _ = h.read(&app, Scope::Visible, h.now() + Duration::from_secs(1)); }
            "bare" => {
                unsafe { PostMessageW(Some(box_), BM_CLICK, WPARAM(0), LPARAM(0)) }.unwrap();
                std::thread::park_timeout(Duration::from_millis(30));
            }
            _ => { step(); }
        }
    }
}

struct Ends(Child);
impl Drop for Ends { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

#[test]
#[ignore = "opens windows and takes the front"]
fn measure() {
    let folder = std::env::temp_dir().join(format!("thirdhand-switch-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "form");
    let h = &form.hands;
    let (theirs, other) = (form.front().unwrap(), h.find("Contract").unwrap().run);
    let way = std::env::var("WAY").unwrap();
    let zlog = folder.join("zero.txt");
    let modes = [("idle", "now"), ("reads", "now"), ("bare", "now"), ("steps", "never"), ("steps", "always"), ("steps", "now")];
    for round in 0..5 {
        for (works, zero) in modes {
            let made = person(&format!("scene {other} {theirs}"));
            if form.front() != Some(theirs) { println!("RESULT {way} {works}/{zero}: no scene: {}", made.lines().find(|l| l.contains("in front") || l.contains("lies over")).unwrap_or("?")); person("leave"); person("tidies"); continue }
            let _ = std::fs::remove_file(&zlog);
            let on = Ends(run_as("works", &[("WORKS", works), ("ZERO", zero), ("ZLOG", zlog.to_str().unwrap())]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
            let told = form.told().len();
            if works == "reads" { pass(h, 700) } else { wait_ms(h, 5000, || form.told().len() > told + if works == "idle" { 0 } else { 2 }); }
            let (go, before) = (AtomicBool::new(true), form.told().len());
            let (did, trace) = std::thread::scope(|s| {
                let look = s.spawn(|| {
                    let mut all: Vec<(u128, String)> = Vec::new();
                    while go.load(SeqCst) {
                        let run = in_front();
                        let name = if run == Some(theirs) { "THEIRS".into() } else if run == Some(other) { "AGENTS".into() } else { kind_in_front() };
                        if all.last().is_none_or(|l| l.1 != name) { all.push((us(h), name)); }
                        std::thread::park_timeout(Duration::from_micros(300));
                    }
                    all
                });
                let does = match way.as_str() { "bar" => "bar Contract".to_owned(), w => w.to_owned() };
                let did = person(&does);
                pass(h, 2500);
                go.store(false, SeqCst);
                (did, look.join().unwrap())
            });
            let line = did.lines().find_map(|l| l.split_once("DID ").map(|x| x.1.to_owned())).unwrap_or(did.clone());
            let zero_at: u128 = line.split(' ').next().unwrap().parse().unwrap_or(0);
            let rel = |t: u128| t as i128 / 1000 - zero_at as i128 / 1000;
            let last = trace.last().unwrap();
            let ended = !["XamlExplorerHostIslandWindow", "ForegroundStaging", "THEIRS", "Shell_TrayWnd", ""].contains(&last.1.as_str());
            let log = std::fs::read_to_string(&zlog).unwrap_or_default();
            let near: Vec<String> = log.lines().filter_map(|l| { let (w, t) = l.split_once(' ')?; let t = rel(t.parse().ok()?); (-1500..2500).contains(&t).then(|| format!("{w}@{t}")) }).collect();
            println!("RESULT {way} {works}/{zero} #{round}: {} list {} steps {} | {} | moves {}: {}", if ended { "WENT" } else { "STUCK" },
                line.split(' ').next_back().unwrap_or(""), form.told().len() - before,
                trace.iter().map(|(t, n)| format!("{n}@{}", rel(*t))).collect::<Vec<_>>().join(" "), near.len(), near.iter().take(8).cloned().collect::<Vec<_>>().join(" "));
            if round == 0 && !did.contains("list true") { println!("{}", did.lines().filter(|l| l.starts_with("button") || l.contains("panicked")).collect::<Vec<_>>().join("; ")); }
            drop(on);
            if !ended { person("leave"); }
            person("tidies");
        }
    }
}
