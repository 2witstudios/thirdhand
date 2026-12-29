//! The app ends in the middle of a lending, in a call of the engine's.

use super::*;
use engine::hands::Hands;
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
        // The second step can begin before the end, and then it is true that nothing of that was done.
        let claims = out.receipts.iter().enumerate().any(|(n, r)| match r {
            Receipt::Confirmed(_) => true,
            Receipt::Failed(r) | Receipt::Refused(r) => n == 0 && saved && !r.done,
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

fn many(name: &str) -> usize {
    std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(50)
}

/// The first row again and again, to see where it crashes.
pub(super) fn again(folder: &Path) {
    for n in 0..many("ROUNDS") {
        let after = [0, 10, 4, 16, 25][n % 5];
        let form = form::open(folder, 1000 + n);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let run = form.run;
        let end = std::thread::spawn(move || {
            let from = clock::now();
            while front::now().app != Some(run.into()) && clock::now().since(from) < Duration::from_secs(8) {
                std::thread::park_timeout(Duration::from_micros(500));
            }
            std::thread::park_timeout(Duration::from_millis(after));
            let _ = Command::new("kill").args(["-KILL", &run.to_string()]).status();
        });
        let steps =
            json!([{"do": "press", "target": "cmd+s"}, {"do": "type", "target": "Name", "text": "Ada"}]);
        let out = engine.act(&call(), "Contract", &steps);
        end.join().unwrap();
        std::thread::park_timeout(Duration::from_millis(300));
        println!("       round {n}, killed {after} ms after it came: {:?}", out.receipts.last());
    }
}

/// An app that says something every half a millisecond is listened to, and let go of in the middle of that, again and again.
pub(super) fn races(folder: &Path) {
    let form = form::open(folder, 900);
    let mac = Mac::default();
    let app = mac.find(&form.run.to_string()).unwrap();
    assert!(Command::new("kill").args(["-USR1", &form.run.to_string()]).status().unwrap().success());
    std::thread::park_timeout(Duration::from_millis(500));
    let (from, mut rounds, mut heard) = (clock::now(), 0_u64, 0);
    let seconds = many("SECONDS_OF_RACE") as u64;
    while clock::now().since(from) < Duration::from_secs(seconds) {
        // The first call listens, and what comes then is counted.
        heard += mac.events(&app, clock::now() + Duration::from_millis(20)).len();
        std::thread::park_timeout(Duration::from_micros(rounds % 40 * 50));
        mac.rest();
        rounds += 1;
        if rounds % 200 == 0 {
            println!("       let go {rounds} times, {heard} heard");
        }
    }
    let void = if heard < rounds as usize { "VOID, it spoke too little: " } else { "" };
    println!("RESULT {void}let go {rounds} times while it spoke, {heard} heard");
}
