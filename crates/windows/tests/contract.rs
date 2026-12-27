//! What every platform has to do alike, on a real form. It opens windows and takes the front, so it runs
//! on machines nobody is using: `cargo test -p windows-hands -- --ignored`.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use hands::contract::{ALL, Stage};
use hands::{Hands, Moment};
use windows_hands::Windows;

struct Form {
    hands: Windows,
    book: PathBuf,
    apps: Vec<Child>,
}

impl Stage for Form {
    fn hands(&self) -> &dyn Hands {
        &self.hands
    }
    fn told(&self) -> Vec<String> {
        std::fs::read_to_string(&self.book).unwrap_or_default().lines().map(str::to_owned).collect()
    }
}

impl Drop for Form {
    fn drop(&mut self) {
        for app in &mut self.apps {
            let _ = app.kill().and_then(|()| app.wait());
        }
    }
}

fn wait(hands: &Windows, what: &str, done: impl Fn() -> bool) {
    let end: Moment = hands.now() + Duration::from_secs(10);
    while !done() {
        assert!(hands.now() < end, "{what}: front {:?}, apps {:?}", hands.person(), hands.apps());
        std::thread::yield_now();
    }
}

fn open(folder: &Path, n: usize) -> Form {
    let book = folder.join(format!("{n}.txt"));
    let copy = |name: &str| {
        let to = folder.join(name);
        if !to.exists() {
            std::fs::copy(env!("CARGO_BIN_EXE_contract-form"), &to).unwrap();
        }
        to
    };
    let mut form = Form { hands: Windows::new(), book, apps: Vec::new() };
    form.apps.push(Command::new(copy("Contract.exe")).arg(&form.book).spawn().unwrap());
    wait(&form.hands, "the form", || form.hands.find("Contract").is_some_and(|a| a.running));
    let theirs =
        Command::new(copy("Someone.exe")).arg(folder.join("someone.txt")).arg("front").spawn().unwrap();
    let pid = u64::from(theirs.id());
    form.apps.push(theirs);
    wait(&form.hands, "the app in front", || form.hands.person().front == Some(pid));
    form
}

#[test]
#[ignore = "opens windows and takes the front"]
fn the_contract() {
    let folder = std::env::temp_dir().join(format!("thirdhand-contract-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut failed = Vec::new();
    for (n, (name, test)) in ALL.iter().enumerate().filter(|(_, (name, _))| name.contains(&only)) {
        let form = open(&folder, n);
        let theirs = form.hands.person().front;
        let from = form.hands.now();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(&form)));
        let mut result = run.unwrap_or_else(|_| Err("it panicked".to_owned()));
        if result.is_ok() && form.hands.person().front != theirs {
            result = Err("the form was left in front".to_owned());
        }
        println!("{} ms  {name}: {result:?}", form.hands.now().since(from).as_millis());
        failed.extend(result.err().map(|e| format!("{name}: {e}")));
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(failed.is_empty(), "{failed:#?}");
}
