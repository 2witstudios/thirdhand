//! The tests that every platform has to pass, on a real form in AppKit behind someone else's app. It opens windows
//! and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test contract -- --ignored`.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;

use std::panic::{AssertUnwindSafe, catch_unwind};

use form::Form;
use hands::Hands;
use hands::contract::{ALL, Stage};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;

struct Desk {
    mac: Mac,
    form: Form,
}

impl Stage for Desk {
    fn hands(&self) -> &dyn Hands {
        &self.mac
    }

    fn told(&self) -> Vec<String> {
        self.form.told()
    }

    fn front(&self) -> Option<u64> {
        form::front().map(u64::from)
    }
}

fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let done = catch_unwind(all).unwrap_or(false);
        std::process::exit(i32::from(!done));
    });
    front::turn(main);
}

/// Runs every test on a form of its own, and says whether all passed.
fn all() -> bool {
    let folder = std::env::temp_dir().join(format!("thirdhand-contract-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let failed = ALL.iter().enumerate().filter(|(n, (name, test))| {
        let began = clock::now();
        let done = catch_unwind(AssertUnwindSafe(|| {
            // It is found by its name, so the last one has to be gone.
            let gone = || Mac::default().find("Contract").is_none_or(|a| !a.running);
            form::wait("the last form to end", || gone().then_some(()));
            let desk = Desk { mac: Mac::default(), form: form::open(&folder, *n) };
            let theirs = Some(desk.form.theirs.into());
            form::wait("the record to show the other app", || (front::now().app == theirs).then_some(()));
            let done = test(&desk);
            println!("       told {:?}", desk.told());
            done
        }));
        front::give_back();
        let why = match done {
            Ok(Ok(())) => None,
            Ok(Err(why)) => Some(why),
            Err(_) => Some("it panicked".into()),
        };
        println!(
            "{} {name} ({:?})",
            if why.is_none() { "ok    " } else { "FAILED" },
            clock::now().since(began)
        );
        why.iter().for_each(|why| println!("       {why}"));
        why.is_some()
    });
    let failed = failed.count();
    println!("{} of {} passed", ALL.len() - failed, ALL.len());
    let _ = std::fs::remove_dir_all(&folder);
    failed == 0
}
