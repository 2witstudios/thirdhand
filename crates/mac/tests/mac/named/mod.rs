//! What controls without a name of their own are called, in SwiftUI's forms.

use super::*;
use engine::hands::{Hands, LONGEST_CALL, Scope};
use engine::view::{Control, Role};

/// Builds an app of windows with forms.
fn build(folder: &Path) {
    let program = folder.join("named");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/named/main.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&program).status();
    assert!(built.unwrap().success());
    form::bundle(folder, &program, "Named");
}

/// Opens it behind the others, with all six windows or a few.
fn open(folder: &Path, with: &[&str]) {
    let app = folder.join("Named.app");
    assert!(Command::new("open").arg("-g").arg(app).arg("--args").args(with).status().unwrap().success());
}

/// Ends it, and waits until it is gone.
fn quit() {
    let _ = Command::new("pkill").args(["-x", "Named"]).status();
    let runs = || Command::new("pgrep").args(["-x", "Named"]).output().unwrap().status.success();
    form::wait("it to quit", || (!runs()).then_some(()));
}

/// Every pop-up holds what a person would call it. It has that name or none, never the one of another: not where two
/// stand side by side, each with a text before it, and not where the text beside it is about something else.
pub(crate) fn by_the_text_it_names(folder: &Path) {
    // Someone else's app is in front, as it is for a person.
    let _theirs = form::open(folder, 3);
    build(folder);
    open(folder, &[]);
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
    // No fewer than say which text is theirs or have a name of their own (run 52197548466).
    assert!(right + none == 38 && none <= 13, "{right} right, {none} without a name");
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
    // Two of one name are nobody's.
    let out = choose("Plan");
    assert!(out.failed && out.text.contains("3 controls have that label"), "{}", out.text);
    quit();
    // The step looks at its control again by itself, and finds the same name. With one window: to read all six again
    // can take longer than the front is lent for (run 52229955401).
    open(folder, &["few"]);
    form::wait("its one window", || read(&Mac::default()).filter(|all| popups(all) == 13));
    let out = choose("Real");
    quit();
    assert!(matches!(out.receipts.last(), Some(Receipt::Confirmed(_))), "{}", out.text);
}
