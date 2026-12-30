//! What was done is never called "not done", whatever goes wrong right after it: an agent that reads that
//! does it again, and a command is sent twice.
// The clock is for threads, which don't live by the fake's.
#![allow(clippy::unwrap_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::Desk;
use engine::guard::Permit;
use engine::receipt::Receipt;
use engine::rules::{Rule, What};
use engine::{Call, Engine, Limits, Outcome};
use hands::fake::{Does, Fake, FakeApp, Mischief, Twist, apps, w};
use hands::{
    Action, Answer, App, Event, Hands, Menu, MenuItem, Moment, Person, Place, Role, Scope, Trouble, View,
};
use serde_json::{Value, json};

/// A form with a pop-up and a button that opens a list of commands.
fn desk(trouble: Option<Mischief>) -> Desk {
    let mut app = apps::form(1);
    let menu = w(Role::MenuButton, "Actions").offers(&["Archive", "Duplicate"]);
    app = FakeApp::new(1, "Form", app.widgets.into_iter().chain([menu]).collect());
    let desk = Desk::new(vec![app]);
    trouble.iter().for_each(|t| desk.fake.world().suffer(1, t));
    desk.person.yes.store(true, Ordering::Relaxed);
    desk
}

/// Whether the choice was made, and whether the last receipt says so.
fn agrees(desk: &Desk, out: &Outcome, when: &str) -> bool {
    let picked = |a: &Action| matches!(a, Action::Pick { .. });
    let picks = desk.fake.world().journal.iter().filter(|e| picked(&e.action)).count();
    assert!(picks <= 1, "it was done twice, {when}:\n{}", out.text);
    let called_done = match out.receipts.last() {
        None => return picks == 1,
        Some(Receipt::Confirmed(_) | Receipt::Sent(_)) => true,
        Some(Receipt::Refused(_)) => false,
        Some(Receipt::Failed(why)) => {
            assert_eq!(why.done, out.text.contains("It was done"), "{}", out.text);
            why.done
        }
    };
    // Another step may be the last one: the click that only shows the list.
    let all = out.receipts.len() == desk_steps(out);
    assert!(!all || called_done == (picks == 1), "{when}, {picks} done:\n{}", out.text);
    picks == 1
}

fn desk_steps(out: &Outcome) -> usize {
    if out.text.contains("click \"Actions\"") { 2 } else { 1 }
}

fn lists() -> [Value; 3] {
    [
        json!([{"do": "choose", "target": "Plan", "text": "Team"}]),
        json!([{"do": "choose", "target": "Actions", "text": "Duplicate"}]),
        json!([{"do": "click", "target": "Actions"}, {"do": "click", "target": "Duplicate"}]),
    ]
}

#[test]
fn a_choice_made_is_not_called_undone_when_a_read_hangs_or_the_app_quits() {
    for steps in lists() {
        let mut done = 0;
        let hung = (1..40).map(Mischief::HungRead);
        let quits = (0..400).step_by(2).map(|ms| Mischief::Itself(ms, Does::Quit));
        let swallowed = (1..6).map(|n| Mischief::Act(n, Twist::Drop));
        for trouble in hung.chain(quits).chain(swallowed) {
            let desk = desk(Some(trouble.clone()));
            let out = desk.act("Form", &steps);
            done += usize::from(agrees(&desk, &out, &format!("{trouble:?}")));
        }
        assert!(done > 20, "it was hardly ever done: {done}");
    }
}

#[test]
fn a_choice_made_is_not_called_undone_when_it_is_cancelled_or_stopped() {
    for (steps, stop) in lists().iter().flat_map(|s| [(s, false), (s, true)]) {
        let mut done = 0;
        for at in 1..120 {
            let desk = desk(None);
            let looks = AtomicUsize::new(0);
            // The engine asks this at every turn.
            let cancelled = || {
                let now = looks.fetch_add(1, Ordering::Relaxed) >= at;
                if now && stop {
                    desk.engine.stop(true);
                }
                now && !stop
            };
            let call = Call { cancelled: &cancelled, ..desk.call() };
            let out = desk.engine.act(&call, "Form", steps);
            done += usize::from(agrees(&desk, &out, &format!("over at look {at}")));
        }
        assert!(done > 5, "it was hardly ever done: {done}");
    }
}

/// A field that changes between the check and the press, at any moment there is.
#[test]
fn nothing_is_sent_off_with_a_field_that_changed_meanwhile() {
    let steps = [
        ("click", "Add contact", ""),
        ("click", "Add contact", ""),
        ("type", "Email", "Ana"),
        ("choose", "Team", "Support"),
        ("open", "Add contact", ""),
    ];
    for ms in 0..700 {
        let desk = Desk::new(vec![apps::contacts(1)]);
        desk.fake.world().suffer(1, &Mischief::Act(3, Twist::Revert(ms)));
        let out = desk.does(&steps);
        let world = desk.fake.world();
        let Some(press) = world.journal.iter().find(|e| matches!(e.action, Action::Open(_))) else {
            continue;
        };
        let read = world.history.iter().rev().find(|s| s.at <= press.at).unwrap();
        let email = read.controls.iter().find(|c| c.label == "Email").unwrap();
        assert_eq!(email.value, "Ana", "changed after {ms} ms:\n{}", out.text);
    }
}

/// A desktop where giving the front back takes until somebody says so.
struct Slow(Arc<Fake>, Mutex<Receiver<()>>, AtomicBool);

impl Hands for Slow {
    fn now(&self) -> Moment {
        self.0.now()
    }
    fn apps(&self) -> Vec<App> {
        self.0.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        self.0.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.0.read(app, scope, until)
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.0.menu(app, which, until)
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        self.0.act(permit, until)
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.0.events(app, until)
    }
    fn person(&self) -> Person {
        self.0.person()
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.0.awaits(app, page);
    }
    fn give_back(&self) {
        self.2.store(true, Ordering::SeqCst);
        let _ = self.1.lock().unwrap().recv();
        self.0.give_back();
    }
}

fn soon(done: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    while !done() && began.elapsed() < Duration::from_secs(2) {
        std::thread::yield_now();
    }
    done()
}

#[test]
fn waiting_for_another_agent_to_give_the_front_back_ends_when_cancelled() {
    let mut desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    let (go, wait) = channel();
    let slow = Arc::new(Slow(desk.fake.clone(), Mutex::new(wait), AtomicBool::new(false)));
    desk.engine = Engine::new(slow.clone(), Limits::default());
    let steps = json!([{"do": "front"}]);
    let (over, asked) = (AtomicBool::new(false), AtomicUsize::new(0));
    std::thread::scope(|s| {
        s.spawn(|| desk.act("Form", &steps));
        let held = soon(|| slow.2.load(Ordering::SeqCst));
        let second = s.spawn(|| {
            let cancelled = || {
                asked.fetch_add(1, Ordering::SeqCst);
                over.load(Ordering::SeqCst)
            };
            desk.engine.act(&Call { cancelled: &cancelled, ..desk.call() }, "Settings", &steps)
        });
        let waits = soon(|| asked.load(Ordering::SeqCst) > 3) && !second.is_finished();
        over.store(true, Ordering::SeqCst);
        let ended = soon(|| second.is_finished());
        // Whatever came of it, so that a failure doesn't hang.
        drop(go);
        assert!(held && waits && ended, "held {held}, waits {waits}, ended {ended}");
        let out = second.join().unwrap();
        assert!(out.text.contains("Cancelled."), "{}", out.text);
    });
}

/// A job counts what was sent, whatever became of it: a mail that seems not to have gone may have.
#[test]
fn a_job_for_one_step_covers_one_whatever_goes_wrong() {
    let twists = [
        None,
        Some(Twist::Drop),
        Some(Twist::Delay(900)),
        Some(Twist::Hang { happens: true }),
        Some(Twist::Hang { happens: false }),
        Some(Twist::Mute),
        Some(Twist::Revert(50)),
    ];
    for twist in twists {
        let mut desk = Desk::new(vec![FakeApp::new(1, "Mail", vec![w(Role::Button, "Send")])]);
        desk.fake.world().suffer(1, &Mischief::Act(1, twist.clone().unwrap_or(Twist::Mute)));
        let once = |mut rule: Rule| {
            rule.times = Some(1);
            rule
        };
        desk.caller.kept = common::may("test.mail", &[What::Send]).kept.into_iter().map(once).collect();
        for _ in 0..2 {
            let out = desk.act("Mail", &json!([{"do": "click", "target": "Send"}]));
            // As whoever keeps the rule does: it was lent one time, and that is gone.
            if out.used.contains_key("kept") {
                desk.caller.kept.clear();
            }
        }
        let sent = desk.fake.world().journal.iter().filter(|e| e.by.iter().any(|by| by.id == "kept")).count();
        assert!(sent <= 1, "{twist:?}: sent {sent} times");
        assert_eq!(desk.person.asked.lock().unwrap().len(), 1, "{twist:?}: the second one asks");
    }
}
