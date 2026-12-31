//! Trial, never to land: how long the first read of a page takes, and what is in front meanwhile. The same file goes into both versions.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use hands::{Hands, LONGEST_CALL, Role, Scope, Trouble, View};
use mac_hands::{Mac, clock};

use super::{form, lines, pasted, raw, show, until};

/// What lies on the screen from the front to the back, by its app, and which app is in front.
fn lies() -> String {
    let name = |pid: u32| {
        let said = std::process::Command::new("ps").args(["-o", "comm=", "-p", &pid.to_string()]).output();
        let said = said.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
        said.rsplit('/').next().unwrap_or_default().to_owned()
    };
    let windows: Vec<String> = form::lying().iter().map(|(id, pid)| format!("{} {id}", name(*pid))).collect();
    format!("in front {}, windows {windows:?}", name(form::front().unwrap_or_default()))
}

pub(super) fn tries(browser: &str, port: u16) {
    let mac = Mac::default();
    let names = ["Buy", "Pay", "Written", "Data", "Empty"];
    let has = |v: &View| names.iter().all(|name| v.controls.iter().any(|c| c.label == *name));
    let asked = clock::now();
    show(browser, port, &format!("http://127.0.0.1:{port}/?key=secret"));
    let from = clock::now();
    println!("TRIAL {browser}: opened in {} ms; {}", from.since(asked).as_millis(), lies());
    let (mut last, mut reads, mut hung, mut whole) = (String::new(), 0, 0, None);
    // The test itself gives up after 20 s. Here it goes on, so that it shows whether the page would have come.
    while whole.is_none() && clock::now().since(from) < Duration::from_secs(60) {
        let began = clock::now();
        let read = mac.find(browser).map(|app| mac.read(&app, Scope::Whole, began + Duration::from_millis(1500)));
        let now = clock::now();
        let how = match &read {
            None => "not found".to_owned(),
            Some(Ok(v)) if !v.loading && has(v) => "whole".to_owned(),
            Some(Ok(v)) => format!("a part, loading {}", v.loading),
            Some(Err(why)) => format!("{why:?}"),
        };
        reads += 1;
        hung += usize::from(matches!(read, Some(Err(Trouble::Hung))));
        let (at, took) = (began.since(from).as_millis(), now.since(began).as_millis());
        println!("TRIAL {browser}: read {reads} at {at} ms took {took} ms: {how}");
        if how != last {
            println!("TRIAL {browser}: {}", lies());
        }
        if how == "whole" {
            whole = Some(now);
        }
        last = how;
        std::thread::park_timeout(Duration::from_millis(100));
    }
    let Some(at) = whole else {
        println!("RESULT {browser} first=never reads={reads} hung={hung}");
        return;
    };
    println!("RESULT {browser} first={} reads={reads} hung={hung}", at.since(from).as_millis());

    let (mut times, mut none, mut in_a_row, mut row) = (Vec::new(), 0, 0, 0);
    for _ in 0..60 {
        let began = clock::now();
        let read = mac.find(browser).map(|app| mac.read(&app, Scope::Whole, began + LONGEST_CALL));
        let took = clock::now().since(began).as_millis();
        times.push(took);
        if let Some(Ok(_)) = read {
            row = 0;
            continue;
        }
        none += 1;
        row += 1;
        in_a_row = in_a_row.max(row);
        let why = read.map(|r| r.err());
        println!("TRIAL {browser}: a later read had no answer after {took} ms: {why:?}; {}", lies());
    }
    times.sort_unstable();
    println!("RESULT {browser} later median={} longest={} none={none} row={in_a_row}", times[30], times[59]);
    if browser != "Safari" {
        return;
    }

    let from = clock::now();
    let done = catch_unwind(AssertUnwindSafe(|| {
        let app = mac.find(browser).unwrap();
        show(browser, port, &format!("http://127.0.0.1:{port}/pasted"));
        until(&mac, &app, "the page to paste in", |v| {
            !v.loading && lines(v).iter().any(|l| l.contains("Pasted 0: ready"))
        });
        raw::alone(i32::try_from(app.run).unwrap(), "Pasted 0");
        until(&mac, &app, "that window alone", |v| {
            v.controls.iter().filter(|c| c.role == Role::Window && c.depth == 0).count() == 1
        });
        pasted::tries(&mac, &app);
    }));
    let how = if done.is_ok() { "ok" } else { "FAILED" };
    println!("RESULT {browser} pasted={how} took={}; {}", clock::now().since(from).as_millis(), lies());
}
