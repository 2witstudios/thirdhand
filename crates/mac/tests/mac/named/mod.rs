//! What controls without a name of their own are called, in SwiftUI's forms.

use super::*;
use engine::hands::{Hands, LONGEST_CALL, Scope};
use engine::view::{Control, Role};

/// Builds an app of windows with forms and opens it behind the others.
pub(crate) fn open(folder: &Path) {
    let program = folder.join("named");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/named/main.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&program).status();
    assert!(built.unwrap().success());
    form::bundle(folder, &program, "Named");
    assert!(Command::new("open").arg("-g").arg(folder.join("Named.app")).status().unwrap().success());
}

/// Throwaway: how often a choice works, by where the list's name is from, how much its app shows, and with or without
/// the names that labels give.
pub(crate) fn by_the_text_it_names(folder: &Path) {
    use std::sync::atomic::Ordering::SeqCst;
    let _theirs = form::open(folder, 3);
    open(folder);
    let bundle = folder.join("Named.app");
    let quit = || {
        let _ = Command::new("pkill").args(["-x", "Named"]).status();
        form::wait("it quits", || {
            (!Command::new("pgrep").args(["-x", "Named"]).output().unwrap().status.success()).then_some(())
        });
    };
    quit();
    let popups = |all: &[Control]| all.iter().filter(|c| c.value.starts_with("is ")).count();
    for round in 0..30 {
        for (n, (kind, old, few)) in
            [("six", false, false), ("six before", true, false), ("one", false, true)].into_iter().enumerate()
        {
            let args: &[&str] = if few { &["--args", "few"] } else { &[] };
            assert!(Command::new("open").arg("-g").arg(&bundle).args(args).status().unwrap().success());
            mac_hands::OLD.store(old, SeqCst);
            let mac = Mac::default();
            let all = form::wait("its windows", || {
                let app = mac.find("Named")?;
                let view = mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).ok()?;
                (popups(&view.controls) == if few { 14 } else { 39 }).then_some(view.controls)
            });
            if round == 0 {
                println!("{}", all.iter().map(|c| format!("       {}\n", c.line())).collect::<String>());
            }
            let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
            let other = if old { "Own" } else { "Real" };
            let both = if (round + n) % 2 == 0 { ["Said", other] } else { [other, "Said"] };
            for (at, name) in both.into_iter().enumerate() {
                eprintln!("{:.6} == {round} {kind}, {name}, {at}", clock::now().0.as_secs_f64());
                let out =
                    engine.act(&call(), "Named", &json!([{"do": "choose", "target": name, "text": "other"}]));
                let ok = matches!(out.receipts.last(), Some(Receipt::Confirmed(_)));
                println!("CHOICE|{kind}|{name}|{at}|{ok}|{:?}|{:?}", out.receipts.last(), out.borrowed);
            }
            quit();
        }
    }
}
