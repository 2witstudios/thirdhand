//! Two agents in one window of the form, which was there before them. What one of them did there gives the other no leave.

use super::*;

pub(crate) fn both() -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-agents-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    // Only the form of this number has a tab with a button in its window.
    let form = form::open(&folder, 11);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let does = |who: u64, step: Value| {
        let had = form.told().len();
        let call = Call { caller: who::agent(who), person: &Nobody, cancelled: &|| false };
        engine.look(&call, Some("Contract"), None, None);
        let out = engine.act(&call, "Contract", &json!([step]));
        pause(400);
        let told = form.told().split_off(had);
        println!("       agent {who}, {step}: {:?}, the form was told {told:?}", out.receipts);
        (format!("{:?}", out.receipts), told)
    };
    let saves = |who| {
        let (said, told) = does(who, json!({"do": "press", "target": "cmd+s"}));
        let went = told.iter().any(|t| t == "Save");
        assert!(went || said.contains(ours::ELSEWHERE), "neither sent nor refused for the window: {said}");
        went
    };
    let clicks = |who, name: &str| does(who, json!({"do": "click", "target": name})).1;
    clicks(1, "News");
    let mut checks = vec![
        ("the one who used the window may send a key there", saves(1)),
        ("the other one may not", !saves(2)),
        ("and that takes nothing from the first", saves(1)),
    ];
    clicks(2, "News");
    checks.push(("once the other one used it too, both may", saves(2) && saves(1)));
    // A button in a tab's own item can have closed that tab, and what is there now is nobody's.
    checks.push(("the first clicks in the tab", clicks(1, "Mute").iter().any(|t| t == "Muted")));
    checks.push(("then neither may", !saves(2) && !saves(1)));
    clicks(2, "News");
    checks.push(("until it uses something again", saves(2) && !saves(1)));
    drop(form);
    let _ = std::fs::remove_dir_all(&folder);
    for (what, ok) in &checks {
        println!("{} {what}", if *ok { "ok    " } else { "WRONG " });
    }
    checks.iter().filter(|(_, ok)| !ok).count()
}
