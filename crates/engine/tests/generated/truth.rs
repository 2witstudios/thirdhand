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
use hands::fake::{Chance, Entry, Fake, FakeApp, Snapshot, World};
use hands::{Action, Control, Moment, Role, Tick};
use serde_json::Value;

use crate::aim::{aims, refusals};
use crate::common;
use crate::fronts::{the_front, the_keys, was_in_front};
use crate::leave::{kept, permits, reach};
use crate::marks::marks;
use crate::pages::pages;
use crate::scenario::{Leave, Scenario};
use crate::tally::Tally;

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
    /// When.
    when: Mutex<Vec<Moment>>,
    /// When the answer was there, and whether a list was open then.
    ended: (Moment, bool),
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let window = self.fake.world().history.last().map_or(Vec::new(), |s| s.controls.clone());
        self.asked.lock().unwrap().push((question.clone(), window));
        self.when.lock().unwrap().push(self.fake.world().now);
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
    // The engine catches its own panics, and says so.
    if out.text.contains("thirdhand itself failed") {
        return Some(("it panicked".into(), out.text));
    }
    let found = receipts(scenario, &world, &out)
        .and_then(|()| done_or_not(scenario, &world, &out))
        .and_then(|()| aims(scenario, &world, &out))
        .and_then(|()| {
            refusals(scenario, &world, &person.when.lock().unwrap(), person.says == Said::No, &out)
        })
        .and_then(|()| pages(scenario, &world, &person.when.lock().unwrap(), &out))
        .and_then(|()| permits(scenario, &world, &asked))
        .and_then(|()| reach(scenario, &world))
        .and_then(|()| fields(&world))
        .and_then(|()| the_front(scenario, &world, &out))
        .and_then(|()| the_keys(&world, &person.when.lock().unwrap(), person.ended.0, &out))
        .and_then(|()| left_behind(scenario, &world, person.ended.1, &out))
        .and_then(|()| marks(scenario, &out.text));
    found.err().map(|what: String| (what, out.text))
}

fn run(scenario: &Scenario) -> (Arc<Fake>, Person, Outcome) {
    let app = scenario.draw();
    let name = app.app.name.clone();
    let fake = Arc::new(Fake::new(vec![app.clone()]));
    {
        let mut world = fake.world();
        world.front = Some(scenario.theirs());
        world.elsewhere_in = scenario.beside.map(|_| 1);
        world.spaces = scenario.beside == Some(true);
        scenario.mischief.iter().for_each(|m| world.suffer(1, m));
    }
    let engine = Engine::new(fake.clone(), Limits::default());
    let mut person = Person {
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
        when: Mutex::default(),
        ended: Default::default(),
    };
    let caller = caller(scenario, &app);
    // The engine looks here at every turn of every loop. One that never ends is seen without waiting.
    let turns = AtomicUsize::new(0);
    let endless = || {
        assert!(turns.fetch_add(1, Ordering::Relaxed) < 200_000, "it never ends");
        false
    };
    let call = Call { caller, person: &person, cancelled: &endless };
    // Half of the agents were told what everything is called, where that asks nobody.
    if told(scenario) {
        let _ = engine.look(&call, Some(&name), None, None);
    }
    let out = engine.act(&call, &name, &Value::Array(scenario.steps.clone()));
    {
        let world = fake.world();
        // What isn't there any more has no list.
        let app = &world.apps[0];
        let open =
            app.controls().iter().any(|c| c.of.is_some()) || app.widgets.iter().any(|w| w.open && w.empty);
        person.ended = (world.now, open && world.apps[0].app.running);
    }
    // An app that hangs can come forward when it wakes, long after we gave up on it. It goes back when the system says
    // that it came.
    let left = {
        let world = fake.world();
        world.apps[0].hangs.since(world.now)
    };
    fake.pass(left + Duration::from_millis(500));
    (fake, person, out)
}

/// Whether the agent has looked before it does anything.
pub(crate) fn told(scenario: &Scenario) -> bool {
    scenario.seed.is_multiple_of(2) && !scenario.new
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
                "front" if was_in_front(world, evidence.at()) => {}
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
        if matches!(receipt, Receipt::Sent(why) if why.words.contains("It already was selected.")) {
            // The last one alone: an earlier press of the step can't vouch for it.
            let last = world.journal.iter().rev().filter(its).find_map(|e| match &e.action {
                Action::Press(c) => Some((e.at, c.id)),
                _ => None,
            });
            let pressed = last.and_then(|(at, id)| before(world, at)?.controls.iter().find(|c| c.id == id));
            if !pressed.is_some_and(is_chosen) {
                return Err(format!("step {} is said to have been selected already, and wasn't", i + 1));
            }
        }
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

/// Whether it shows as chosen, so that a click on it can leave it as it is. A click on a box never does.
fn is_chosen(c: &Control) -> bool {
    match (c.role, c.tick) {
        (Role::Checkbox | Role::Switch, _) => false,
        (Role::Radio, Some(tick)) => tick == Tick::On,
        _ => c.selected,
    }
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

fn left_behind(scenario: &Scenario, world: &World, open: bool, out: &Outcome) -> Checked {
    let most = PER_STEP * (1 + scenario.steps.len() as u32);
    if world.now.0 > most {
        return Err(format!("it took {:.0} s", world.now.0.as_secs_f64()));
    }
    let says = |words| out.text.contains(words);
    let stays = says("Its list of options stays open.");
    if open && !stays && !says("Its list of options may still be open.") {
        return Err("a list of options was left open".into());
    }
    if stays && !open {
        return Err("a list that is closed is said to stay open".into());
    }
    Ok(())
}
