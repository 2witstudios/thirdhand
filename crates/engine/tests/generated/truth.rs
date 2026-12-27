//! Holds what the engine said against what really happened. The fake keeps what its apps show apart from
//! what they were told, so a lie shows here and nowhere in the answer.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::receipt::{Evidence, Receipt};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Engine, Limits, Outcome};
use hands::fake::{Chance, Does, Entry, Fake, FakeApp, Mischief, Snapshot, World};
use hands::{Action, Control, Moment, Role, Tick};
use serde_json::Value;

use crate::common;
use crate::leave::{kept, permits, reach};
use crate::marks::marks;
use crate::scenario::{Leave, Scenario};
use crate::tally::Tally;

/// The person's own app.
const THEIRS: u64 = 99;
/// Longer than any honest list takes on the clock of the desktop: per step, and once.
const PER_STEP: Duration = Duration::from_secs(45);

struct Person {
    fake: Arc<Fake>,
    says: Said,
    /// What the control turns into while the person thinks.
    meanwhile: Option<&'static str>,
    chance: Mutex<Chance>,
    /// What was asked, and the window it was asked about.
    asked: Mutex<Vec<(Question, Vec<Control>)>>,
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let window = self.fake.world().history.last().map_or(Vec::new(), |s| s.controls.clone());
        self.asked.lock().unwrap().push((question.clone(), window));
        // Meanwhile the window goes on.
        let thinks = self.chance.lock().unwrap().below(4_000);
        self.fake.pass(Duration::from_millis(thinks));
        if let Some(other) = self.meanwhile {
            let mut world = self.fake.world();
            let widgets = world.app(1).into_iter().flat_map(|a| &mut a.widgets).map(|w| &mut w.control);
            let mut named = widgets.filter(|c| c.role == Role::Button && !c.label.is_empty());
            if let Some(control) = named.find(|c| question.what.contains(&c.label)) {
                other.clone_into(&mut control.label);
            }
        }
        self.says
    }
}

/// Runs a scenario. What is wrong with it, if anything, and the answer the agent got.
pub(crate) fn wrong(scenario: &Scenario, tally: &mut Tally) -> Option<(String, String)> {
    let run = catch_unwind(AssertUnwindSafe(|| run(scenario)));
    let (fake, person, out) = match run {
        Ok(done) => done,
        Err(why) => {
            let said = why.downcast_ref::<String>().cloned();
            let said = said.or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_owned()));
            return Some((format!("it panicked: {}", said.unwrap_or_default()), String::new()));
        }
    };
    let world = fake.world();
    let asked = person.asked.lock().unwrap();
    tally.count(&world, asked.len(), &out);
    let found = receipts(scenario, &world, &out)
        .and_then(|()| done_or_not(scenario, &world, &out))
        .and_then(|()| permits(scenario, &world, &asked))
        .and_then(|()| reach(scenario, &world))
        .and_then(|()| fields(&world))
        .and_then(|()| the_front(scenario, &world, &out))
        .and_then(|()| left_behind(scenario, &world))
        .and_then(|()| marks(scenario, &out.text));
    found.err().map(|what: String| (what, out.text))
}

fn run(scenario: &Scenario) -> (Arc<Fake>, Person, Outcome) {
    let app = scenario.draw();
    let name = app.app.name.clone();
    let fake = Arc::new(Fake::new(vec![app.clone()]));
    {
        let mut world = fake.world();
        world.front = Some(THEIRS);
        scenario.mischief.iter().for_each(|m| world.suffer(1, m));
    }
    let engine = Engine::new(fake.clone(), Limits::default());
    let person = Person {
        fake: fake.clone(),
        says: match scenario.leave {
            Leave::SaysYes | Leave::Never => Said::Once,
            Leave::SaysAlways => Said::Always,
            Leave::Job => Said::Job,
            _ => Said::No,
        },
        meanwhile: scenario.meanwhile,
        chance: Mutex::new(Chance(scenario.seed)),
        asked: Mutex::default(),
    };
    let caller = caller(scenario, &app);
    // The engine looks here at every turn of every loop. One that never ends is seen without waiting.
    let turns = AtomicUsize::new(0);
    let endless = || {
        assert!(turns.fetch_add(1, Ordering::Relaxed) < 200_000, "it never ends");
        false
    };
    let call = Call { caller, person: &person, cancelled: &endless };
    let out = engine.act(&call, &name, &Value::Array(scenario.steps.clone()));
    // An app that hung can wake and come forward as the call ends. It goes back when the system says that it came.
    fake.pass(Duration::from_millis(500));
    (fake, person, out)
}

fn caller(scenario: &Scenario, app: &FakeApp) -> Caller {
    let mut caller = Caller::at(match scenario.leave {
        Leave::Off => Level::Off,
        Leave::Full | Leave::FullNever => Level::Full,
        _ => Level::Ask,
    });
    caller.job = (scenario.leave == Leave::Job).then(|| "a job".to_owned());
    if scenario.leave == Leave::Kept {
        caller.kept = kept(app);
    }
    if [Leave::Never, Leave::FullNever].contains(&scenario.leave) {
        let never = |what| Rule { answer: Answer::Never, ..common::allows("no", Some(what), Where::AnyApp) };
        caller.layers[0].rules = vec![never(What::Send), never(What::Delete)];
    }
    if scenario.new { caller } else { common::known(caller) }
}

pub(crate) type Checked = Result<(), String>;

/// Every `confirmed` is true: the app was told, or held what it was given, when that was seen.
fn receipts(scenario: &Scenario, world: &World, out: &Outcome) -> Checked {
    if out.receipts.len() > scenario.steps.len() {
        return Err("more receipts than steps".into());
    }
    let mut used = Vec::new();
    for (i, (receipt, step)) in out.receipts.iter().zip(&scenario.steps).enumerate() {
        let Receipt::Confirmed(evidence) = receipt else { continue };
        let lie = |why: &str| Err(format!("step {} is confirmed, but {why}", i + 1));
        let snapshot = world.history.iter().rev().find(|s| s.at == evidence.at());
        let verb = step["do"].as_str().unwrap_or("");
        let Some(ticket) = evidence.proves() else {
            let target = step["target"].as_str().unwrap_or("");
            match verb {
                "front" if !world.borrowed.is_empty() || world.is_lent() => {}
                "wait" if snapshot.is_some_and(|s| shows(s, target)) => {}
                _ => return lie("nothing proves it"),
            }
            continue;
        };
        if used.contains(&ticket) {
            return lie("by what proved another step");
        }
        used.push(ticket);
        let Some(entry) = world.journal.iter().find(|e| e.ticket == ticket) else {
            return lie("nothing was done to the app");
        };
        if !fits(step, &entry.action) {
            return lie("something else was done");
        }
        let Some(snapshot) = snapshot else { return lie("nobody looked then") };
        if !true_then(entry, evidence, snapshot, world) {
            return lie("the app didn't know of it");
        }
    }
    Ok(())
}

/// What was done is not called undone, or an agent does it again. And what is called done was.
fn done_or_not(scenario: &Scenario, world: &World, out: &Outcome) -> Checked {
    let ends = out.began.iter().skip(1).copied().chain([Moment(Duration::MAX)]);
    for (i, (receipt, (began, end))) in out.receipts.iter().zip(out.began.iter().zip(ends)).enumerate() {
        let step = &scenario.steps[i];
        if ["wait", "front"].contains(&step["do"].as_str().unwrap_or("")) {
            continue;
        }
        // Setting a field right that changed is no part of the step, and may choose from a list. Nor is showing options
        // again that were closed while the person was asked.
        let mut before = world.journal.iter().filter(|e| e.at <= *began);
        let earlier: Vec<&Action> = before.by_ref().map(|e| &e.action).collect();
        let within = |e: &&Entry| e.at > *began && e.at <= end;
        let shut = |id| {
            let mut closed = world.journal.iter().filter(within);
            closed.any(|e| matches!(&e.action, Action::Fold(c) if c.id == id))
        };
        let again = |a: &Action| match a {
            Action::Pick { of, .. } if of.role != Role::MenuButton => earlier.contains(&a),
            Action::Unfold(c) => {
                shut(c.id) || earlier.iter().any(|e| matches!(e, Action::Pick { of, .. } if of.id == c.id))
            }
            _ => false,
        };
        let its = |e: &&Entry| within(e) && fits(step, &e.action);
        let was = world.journal.iter().filter(its).any(|e| !again(&e.action));
        let called = match receipt {
            Receipt::Confirmed(_) => continue,
            Receipt::Sent(why) | Receipt::Refused(why) | Receipt::Failed(why) => why.done,
        };
        if called && !was && !world.journal.iter().any(|e| its(&e)) {
            return Err(format!("step {} is called done, and wasn't", i + 1));
        }
        if !called && was {
            return Err(format!("step {} was done, and is called not done", i + 1));
        }
    }
    Ok(())
}

/// Whether an action is the sort of thing a step asks for.
fn fits(step: &Value, action: &Action) -> bool {
    let text = step["text"].as_str().unwrap_or("");
    match (step["do"].as_str().unwrap_or(""), action) {
        ("type", Action::Write(_, t)) => t == text,
        ("type", Action::Set(_, n)) => text.parse() == Ok(*n),
        ("choose", Action::Pick { option, .. }) => option.label.to_lowercase().contains(&text.to_lowercase()),
        ("click", Action::Press(_) | Action::Focus(_) | Action::Unfold(_) | Action::Pick { .. })
        | ("open", Action::Open(_))
        | ("menu", Action::Menu(_))
        | ("press", Action::Keys(..) | Action::Menu(_)) => true,
        _ => false,
    }
}

fn true_then(entry: &Entry, evidence: &Evidence, snapshot: &Snapshot, world: &World) -> bool {
    let by = |c: &Control| snapshot.knows.get(&c.id);
    let told = world.handled.iter().any(|(at, t)| *t == entry.ticket && *at <= evidence.at());
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    match &entry.action {
        Action::Write(c, text) => by(c).is_some_and(|k| words(&k.value) == words(text)),
        Action::Set(c, n) => by(c).is_some_and(|k| k.value.parse() == Ok(*n)),
        Action::Pick { of, option } if of.role != Role::MenuButton => {
            by(of).is_some_and(|k| k.value == option.label)
        }
        Action::Focus(c) => snapshot.focus == Some(c.id),
        Action::Unfold(c) => snapshot.controls.iter().any(|o| o.of == Some(c.id)),
        Action::Press(c) if matches!(c.role, Role::Checkbox | Role::Switch) => {
            let other = if c.tick == Some(Tick::On) { Tick::Off } else { Tick::On };
            by(c).is_some_and(|k| k.tick == Some(other))
        }
        Action::Press(c) if c.role == Role::Radio => by(c).is_some_and(|k| k.tick == Some(Tick::On)),
        Action::Press(c) if matches!(c.role, Role::Tab | Role::Row) => {
            told || by(c).is_some_and(|k| k.selected)
        }
        // What has no state to show needs the app's word, and something to have come of it.
        _ => {
            told && before(world, entry.at)
                .is_none_or(|b| (&b.controls, &b.files) != (&snapshot.controls, &snapshot.files))
        }
    }
}

/// The window as the engine last read it by then.
pub(crate) fn before(world: &World, at: Moment) -> Option<&Snapshot> {
    world.history.iter().rev().find(|s| s.at <= at)
}

/// Before anything that could send them off, every field still showed what this call had put there.
fn fields(world: &World) -> Checked {
    let mut filled: Vec<(&Control, &str)> = Vec::new();
    for e in &world.journal {
        match &e.action {
            Action::Write(c, text) => {
                filled.retain(|(f, _)| f.id != c.id);
                filled.push((c, text));
            }
            action if action.commits() => {
                let Some(then) = before(world, e.at) else { continue };
                for (c, text) in filled.drain(..) {
                    let now = then.controls.iter().find(|n| n.id == c.id);
                    if now.is_some_and(|n| plain(&n.value) != plain(text)) {
                        return Err(format!("{:?} had changed when this was done: {action:?}", c.label));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn plain(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn shows(snapshot: &Snapshot, text: &str) -> bool {
    let text = plain(text);
    snapshot.controls.iter().any(|c| plain(&c.label).contains(&text) || plain(&c.value).contains(&text))
}

/// The front is borrowed when the person's hands are still, for a moment, and always given back.
fn the_front(scenario: &Scenario, world: &World, out: &Outcome) -> Checked {
    let clings = |n| scenario.mischief.iter().any(|m| matches!(m, Mischief::Clings(c) if *c >= n));
    // Where the system won't, the answer has to say so.
    let says = |words| out.text.contains(words);
    // One that hung can come after the answer, and that says that it may. If the system then won't, nobody is there to say it.
    let late = clings(2) && says("The app was asked to come forward, and the system didn't say that it did.");
    let told = clings(1) && says("The front couldn't be given back") || late;
    if world.is_lent() && !told {
        return Err("the front was never given back".into());
    }
    let itself = scenario.mischief.iter().any(|m| matches!(m, Mischief::Itself(_, Does::ComeForward)));
    // One that hangs as it comes, and calls itself forward when it wakes. Later than half a second that isn't our doing.
    let again = scenario.mischief.iter().any(|m| matches!(m, Mischief::Coming(Does::ComeForward)));
    let ended = world.borrowed.iter().map(|(at, took)| *at + *took).filter(|t| *t <= world.came).max();
    let again = again && ended.is_some_and(|t| world.came.since(t) > Duration::from_millis(500));
    // One that comes by itself when it is clicked wasn't borrowed. It is sent back if it comes within half a second, and
    // where the system won't, there is nothing to say it of.
    // By which control it is: it can be called something else by now.
    let app = scenario.draw();
    let rise = app.widgets.iter().find(|w| w.control.label.starts_with("Rise")).map(|w| w.control.id);
    let rises = |e: &&Entry| matches!(&e.action, Action::Press(c) | Action::Open(c) if Some(c.id) == rise);
    let mut before = world.journal.iter().filter(|e| e.at <= world.came);
    let late = |e: &Entry| world.came.since(e.at) > Duration::from_millis(500);
    let rose = before.rfind(rises).is_some_and(|e| clings(1) || late(e));
    if world.front != Some(THEIRS) && !itself && !again && !told && !rose {
        return Err("the person's app isn't in front any more".into());
    }
    let limits = Limits::default();
    // It is asked once more after the time it may take to say so.
    let most = limits.borrow + if clings(1) { Duration::from_millis(100) } else { Duration::ZERO };
    for (_, took) in &world.borrowed {
        // Where the system won't, twice, it is back only once the app goes, and then there is nothing to say any more.
        if *took > most && !told && !clings(2) {
            return Err(format!("the front was borrowed for {} ms", took.as_millis()));
        }
    }
    // By when it was asked for: an app that hangs then can come while they type, and goes back at once.
    let typing = |at: &Moment| world.busy.iter().any(|(from, to)| from <= at && *at < *to + limits.still);
    if world.asked.iter().any(typing) {
        return Err("the front was borrowed while the person was typing".into());
    }
    Ok(())
}

fn left_behind(scenario: &Scenario, world: &World) -> Checked {
    let most = PER_STEP * (1 + scenario.steps.len() as u32);
    if world.now.0 > most {
        return Err(format!("it took {:.0} s", world.now.0.as_secs_f64()));
    }
    let open = world.apps[0].widgets.iter().any(|w| w.open);
    if open && scenario.mischief.is_empty() {
        return Err("a list of options was left open".into());
    }
    Ok(())
}
