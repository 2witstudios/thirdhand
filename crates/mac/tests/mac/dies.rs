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
        let (front, saved) = (form::front(), form.told().iter().any(|t| t == "Save"));
        println!(
            "       killed {after} ms after it came, still lent {while_lent}, saved {saved}, {:?}, lent {:?}\n{}",
            out.receipts,
            out.borrowed,
            text(&out)
        );
        let claims = out.receipts.iter().any(|r| match r {
            Receipt::Confirmed(_) => true,
            Receipt::Failed(r) | Receipt::Refused(r) => saved && !r.done,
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
