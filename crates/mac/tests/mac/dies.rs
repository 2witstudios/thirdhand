//! The app ends in the middle of a lending, in a call of the engine's.

use super::*;
use engine::record::Who;

/// Killed as it comes forward, a little later, and about when the front is given back. Their app is back each time, and the receipt
/// says that the app has ended. It never says that something was done which wasn't.
pub(super) fn in_a_lending(folder: &Path) {
    let mut wrong = Vec::new();
    for (n, after) in [0, 10, 25, 50, 100].into_iter().enumerate() {
        let form = form::open(folder, 70 + n);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let run = form.run;
        // A key goes only to a window that something was used in.
        engine.act(&call(), "Contract", &json!([{"do": "click", "target": "News"}]));
        let end = std::thread::spawn(move || {
            let from = clock::now();
            let lent = || front::now().app == Some(run.into()) && matches!(front::now().by, Who::Us(_));
            while !lent() && clock::now().since(from) < Duration::from_secs(8) {
                std::thread::park_timeout(Duration::from_micros(500));
            }
            std::thread::park_timeout(Duration::from_millis(after));
            let was = lent();
            assert!(Command::new("kill").args(["-KILL", &run.to_string()]).status().unwrap().success());
            was
        });
        let steps =
            json!([{"do": "press", "target": "cmd+s"}, {"do": "type", "target": "Name", "text": "Ada"}]);
        let out = engine.act(&call(), "Contract", &steps);
        let while_lent = end.join().unwrap();
        form::wait("their app in front", || (form::front() == Some(form.theirs)).then_some(()));
        std::thread::park_timeout(Duration::from_millis(1500));
        let told = |what| form.told().iter().any(|t| t == what);
        let (front, saved) = (form::front(), told("Save"));
        println!(
            "       killed {after} ms after it came, still lent {while_lent}, saved {saved}, {:?}, lent {:?}\n{}",
            out.receipts,
            out.borrowed,
            text(&out)
        );
        // The second step can begin before the end, and then it can be true that nothing of that was done.
        let claims = out.receipts.iter().enumerate().any(|(n, r)| match r {
            Receipt::Confirmed(_) => true,
            Receipt::Failed(r) | Receipt::Refused(r) => {
                !r.done && if n == 0 { saved } else { told("Name=Ada") }
            }
            Receipt::Sent(_) => false,
        });
        let says = out.text.contains("no longer running");
        if front != Some(form.theirs) || front::now().theirs != Some(form.theirs.into()) || claims || !says {
            wrong.push(format!(
                "after {after} ms: in front {front:?}, saved {saved}, says {says}: {:?}",
                out.receipts
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The person says yes to every question.
struct Yes;

impl Ask for Yes {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::Once
    }
}

/// The agent itself quits the app: by its key, which works only in front, and by a menu item from behind. Their app is in front after it, and
/// no receipt says that nothing was done.
pub(super) fn by_a_step(folder: &Path) {
    let mut wrong = Vec::new();
    for (n, (step, line)) in [
        (json!({"do": "press", "target": "cmd+q"}), "Quit in front"),
        (json!({"do": "menu", "target": "File > Quit"}), "Quit"),
    ]
    .into_iter()
    .enumerate()
    {
        let form = form::open(folder, 80 + n);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let ask = Call { caller: Caller::at(Level::Full), person: &Yes, cancelled: &|| false };
        let out = engine.act(&ask, "Contract", &json!([step.clone()]));
        println!(
            "       {step}: lent {} times\n{}\n       {:?}",
            out.borrowed.len(),
            text(&out),
            out.receipts
        );
        form::wait("the form to be told", || form.told().iter().any(|t| t == line).then_some(()));
        std::thread::park_timeout(Duration::from_millis(1500));
        let done = matches!(out.receipts.last(), Some(Receipt::Confirmed(_) | Receipt::Sent(_)))
            || matches!(out.receipts.last(), Some(Receipt::Failed(r)) if r.done);
        let once = form.told().iter().filter(|t| t.starts_with("Quit")).count() == 1;
        if !done || !once || form::front() != Some(form.theirs) || out.borrowed.is_empty() != (n == 1) {
            wrong.push(format!(
                "{step}: {:?}, in front {}, told {:?}",
                out.receipts,
                form::in_front(),
                form.told()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
