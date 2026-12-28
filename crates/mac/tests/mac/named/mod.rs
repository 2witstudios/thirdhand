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

/// Every pop-up holds what a person would call it. It has that name or none, never the one of another: not where two
/// stand side by side, each with a text before it, and not where the text beside it is about something else.
pub(crate) fn by_the_text_it_names(folder: &Path) {
    open(folder);
    let read = |mac: &Mac| {
        let app = mac.find("Named")?;
        mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL).ok().filter(|v| !v.cut).map(|v| v.controls)
    };
    let popups = |all: &[Control]| all.iter().filter(|c| c.value.starts_with("is ")).count();
    let mac = Mac::default();
    form::wait("the six forms", || read(&mac).filter(|all| popups(all) == 38));
    // One by one, and then in one question for each window.
    let mac = Mac::default();
    let (first, then) = (read(&mac).unwrap(), read(&mac).unwrap());
    assert_eq!(then, read(&mac).unwrap(), "by the texts that were known to name them");
    println!("{}", first.iter().map(|c| format!("       {}\n", c.line())).collect::<String>());
    assert_eq!(first, then, "the same, with the same numbers");
    let (mut right, mut none, mut wrong) = (0, 0, Vec::new());
    for c in &first {
        match c.value.strip_prefix("is ") {
            Some(truth) if c.label == truth => right += 1,
            Some(_) if c.label.is_empty() => none += 1,
            Some(_) => wrong.push(c),
            None => {}
        }
    }
    println!("       {right} right, {none} without a name, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{wrong:?}");
    // As many as say which text is theirs or have a name of their own (run 52197548466).
    assert_eq!((right, none), (25, 13));
    // A grouped form, as in System Settings: there a switch too has its name only from the text it names.
    let grouped = first.iter().skip_while(|c| c.role != Role::Window || c.label != "grouped").skip(1);
    let grouped: Vec<_> = grouped.take_while(|c| c.role != Role::Window).collect();
    for (role, name) in [
        (Role::Popup, "Plan"),
        (Role::Popup, "Billing period"),
        (Role::Popup, "Country"),
        (Role::Popup, "Region"),
        (Role::Switch, "News"),
    ] {
        assert!(grouped.iter().any(|c| c.role == role && c.label == name), "{name} in {grouped:#?}");
    }
    let called = |role, name: &str| first.iter().filter(|c| c.role == role && c.label == name).count();
    assert_eq!((called(Role::Checkbox, "News"), called(Role::Field, "Name")), (2, 3));

    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let choose = |target: &str| {
        let out = engine.act(&call(), "Named", &json!([{"do": "choose", "target": target, "text": "other"}]));
        println!("{}", text(&out));
        out
    };
    assert!(matches!(choose("Real").receipts.last(), Some(Receipt::Confirmed(_))));
    // Two of one name are nobody's.
    let out = choose("Plan");
    assert!(out.failed && out.text.contains("3 controls have that label"), "{}", out.text);
    let _ = Command::new("pkill").args(["-x", "Named"]).status();
}

/// Throwaway: how much longer a read takes with the names than without, taken in turn.
pub(crate) fn cost(folder: &Path) {
    use std::sync::atomic::Ordering::Relaxed;
    let program = folder.join("large");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/named/large.swift");
    assert!(
        Command::new("swiftc")
            .args(["-O", "-swift-version", "5", source, "-o"])
            .arg(&program)
            .status()
            .unwrap()
            .success()
    );
    let kinds = ["form20", "form150", "table", "plain", "icons"];
    for kind in kinds {
        let name = format!("Large{kind}");
        form::bundle(folder, &program, &name);
        assert!(
            Command::new("open")
                .arg("-g")
                .arg(folder.join(format!("{name}.app")))
                .args(["--args", kind])
                .status()
                .unwrap()
                .success()
        );
        measure(kind, &name, 60);
        let _ = Command::new("pkill").args(["-x", &name]).status();
    }
    for (kind, box_) in [
        ("unnamed", "<input type=checkbox><i>x</i><br>"),
        ("labelled", "<label><input type=checkbox> some words</label><br>"),
        ("pointed", "<label for=X>some words</label><select id=X><option>a</option></select><br>"),
    ] {
        let page = folder.join("large.html");
        let rows: String = (0..400).map(|n| box_.replace('X', &format!("i{n}"))).collect();
        std::fs::write(&page, format!("<!doctype html><title>Large</title><button>Buy</button>{rows}"))
            .unwrap();
        let profile = format!("--user-data-dir={}", folder.join(format!("profile-{kind}")).display());
        let mut open = Command::new("open");
        open.args([
            "-g",
            "-a",
            "Google Chrome",
            "-n",
            "--args",
            "--no-first-run",
            "--no-default-browser-check",
        ]);
        assert!(open.arg(&profile).arg(&page).status().unwrap().success());
        std::thread::park_timeout(Duration::from_secs(5));
        measure(&format!("chrome {kind}"), "Google Chrome", 300);
        let _ = Command::new("pkill").args(["-f", "--", &profile]).status();
        std::thread::park_timeout(Duration::from_secs(1));
    }

    fn measure(kind: &str, name: &str, least: usize) {
        let time = |mac: &Mac| {
            let app = mac.find(name).unwrap();
            let from = clock::now();
            let view = mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL);
            (clock::now().since(from).as_secs_f64() * 1000.0, view)
        };
        let (mac, mut many) = (Mac::default(), 0);
        for _ in 0..60 {
            let now = time(&mac).1.map_or(0, |v| if v.cut || v.loading { 0 } else { v.controls.len() });
            let settled = now >= least && now == many;
            many = now;
            if settled {
                break;
            }
            std::thread::park_timeout(Duration::from_millis(250));
        }
        if many < least {
            println!("COST {kind}: NOT MEASURED, {many} controls");
            return;
        }
        let mut all: [[Vec<f64>; 3]; 2] = Default::default();
        let (mut names, mut bad) = ([0; 3], [0; 3]);
        let began = clock::now();
        let mut n = 0usize;
        // Each way as often as the others, in every order.
        while n < 18 || n < 90 && n % 6 != 0 || n < 90 && clock::now().since(began) < Duration::from_secs(40)
        {
            let order = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1], [2, 1, 0], [1, 0, 2]][n / 3 % 6];
            let way: usize = order[n % 3];
            n += 1;
            mac_hands::WAY.store(way as u8, Relaxed);
            let mac = Mac::default();
            // A browser builds its page anew for each: a first read of it says nothing.
            let page = name == "Google Chrome";
            if page {
                let whole = |v: &engine::view::View| !v.cut && !v.loading && v.controls.len() >= least;
                form::wait("the page", || time(&mac).1.ok().filter(whole));
                let _ = time(&mac);
            }
            for again in usize::from(page)..7 {
                let (took, view) = time(&mac);
                match view {
                    Ok(v) if !v.cut => {
                        names[way] =
                            v.controls.iter().filter(|c| c.role.acts() && !c.label.is_empty()).count();
                    }
                    _ => bad[way] += 1,
                }
                all[usize::from(again > 0)][way].push(took);
            }
        }
        mac_hands::WAY.store(2, Relaxed);
        for (which, ways) in ["first", "later"].iter().zip(&mut all) {
            let mut base = 0.0;
            for (way, v) in ["without", "few", "carried"].iter().zip(ways) {
                if v.is_empty() {
                    continue;
                }
                v.sort_by(f64::total_cmp);
                let at = |part: usize| v[(v.len() * part / 100).min(v.len() - 1)];
                if *way == "without" {
                    base = at(50);
                }
                let slow = v.iter().filter(|t| **t > 1000.0).count();
                println!(
                    "COST {kind} ({many}) {which} {way}: median {:.1} ({:+.1}%), 25-75% {:.1}-{:.1}, 90% {:.1}, worst {:.1}, over 1 s {slow} of {}",
                    at(50),
                    (at(50) / base - 1.0) * 100.0,
                    at(25),
                    at(75),
                    at(90),
                    v[v.len() - 1],
                    v.len()
                );
            }
        }
        println!("COST {kind} named {names:?}, cut or failed {bad:?}");
    }
}
