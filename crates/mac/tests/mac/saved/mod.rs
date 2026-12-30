//! What an app saves of a text in a field that it hears of only once the field is left, and whether the agent is told of that.

use super::*;

/// How the engine says it.
const LOOK_AT_WHAT_IT_SAVED: &str = "look at what it saved, not at the field";

/// How often it says that of a text it wrote.
pub(crate) fn said(out: &Outcome) -> usize {
    out.text.matches(LOOK_AT_WHAT_IT_SAVED).count()
}

fn signal(name: &str, pid: u32) {
    let _ = Command::new("kill").args([name, &pid.to_string()]).status();
}

fn bring(pid: u32) {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32).unwrap();
    app.activateWithOptions(NSApplicationActivationOptions::empty());
    form::wait("it to be in front", || (form::front() == Some(pid)).then_some(()));
}

/// Three usual ways of AppKit's, in a window that was never in front or was once, with the press on Save in the same call or in one of its
/// own. The app saves what stood there before, though the field shows the new text, and the agent hears of it each time.
/// Run once more without the line that tells it (`mac-hands.yml`): then nobody hears of it.
pub(crate) fn what_stood_there_before(folder: &Path) {
    let planted = std::env::var("THIRDHAND_PLANTED").is_ok();
    if planted {
        // Else the first row has.
        form::build(folder);
    }
    let theirs = form::open(folder, 70);
    let program = folder.join("saved");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/saved/main.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&program).status();
    assert!(built.unwrap().success());
    form::bundle(folder, &program, "Saved");
    let (mut rounds, mut old, mut told) = (0, 0, 0);
    for field in ["Ended", "Acted", "Bound"] {
        for (before, calls) in [(false, 1), (false, 2), (true, 1), (true, 2)] {
            for n in 0..if planted { 1 } else { 4 } {
                let book = folder.join(format!("saved-{rounds}"));
                let mut open = Command::new("open");
                open.args(["-n", "-g"]).arg(folder.join("Saved.app")).arg("--args").arg(&book);
                assert!(open.status().unwrap().success());
                let pid = book.with_extension("pid");
                let run: u32 = form::wait("Saved", || std::fs::read_to_string(&pid).ok()?.parse().ok());
                if before {
                    bring(run);
                    bring(theirs.theirs);
                }
                let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
                let act = |steps: Value| engine.act(&call(), &run.to_string(), &steps);
                let want = (41 + n).to_string();
                let write = json!({"do": "type", "target": field, "text": want});
                let save = json!({"do": "click", "target": "Save"});
                let outs = if calls == 1 {
                    vec![act(json!([write, save]))]
                } else {
                    vec![act(json!([write])), act(json!([save]))]
                };
                let kept = form::wait("what it saved", || {
                    std::fs::read_to_string(&book).ok().filter(|kept| kept.ends_with('\n'))
                });
                signal("-KILL", run);
                let has = kept.split_whitespace().any(|one| one == format!("{field}={want}"));
                let shows = outs.iter().any(|out| out.text.contains(&format!("\"{field}\" = \"{want}\"")));
                // In the answer to the text itself, and once.
                let hears = said(&outs[0]) == 1 && outs[1..].iter().all(|out| said(out) == 0);
                let front = form::front() == Some(theirs.theirs);
                println!(
                    "       {field}, in front before: {before}, calls: {calls}: saved {}, the field shows it: {shows}, told: {hears}",
                    kept.trim()
                );
                assert!(front, "{} is in front afterwards", form::in_front());
                if n == 0 {
                    outs.iter().for_each(|out| println!("{}", text(out)));
                }
                (rounds, old, told) =
                    (rounds + 1, old + usize::from(!has && shows), told + usize::from(hears));
            }
        }
    }
    println!("       of {rounds}, {old} saved what stood there before, and {told} were told");
    assert_eq!(old, rounds, "it saves the text now, so the sentence may no longer be needed");
    assert_eq!(told, if planted { 0 } else { rounds });
}
