//! The fake desktop is a platform like the others, and the contract tests can tell when one isn't.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use hands::contract::{ALL, Stage};
use hands::fake::{Chance, Does, Fake, Manner, Mischief, Twist, Widget, apps};
use hands::{
    Answer, App, Event, Hands, LONGEST_CALL, Menu, MenuItem, Moment, Permit, Person, Place, Scope, Trouble,
    View,
};

/// The desktop, and what works only in front on it.
struct Form(Fake, Vec<&'static str>);

impl Form {
    fn new(manner: Manner) -> Form {
        let mut form = apps::contract(1);
        form.manner = manner;
        let fake = Fake::new(vec![form]);
        Form(fake, Vec::new())
    }
}

impl Stage for Form {
    fn hands(&self) -> &dyn Hands {
        &self.0
    }
    fn told(&self) -> Vec<String> {
        self.0.world().apps[0].record.clone()
    }
    fn front(&self) -> Option<u64> {
        self.0.world().front
    }
    fn only_in_front(&self) -> &[&str] {
        &self.1
    }
}

fn failing(stage: impl Fn() -> Form) -> Vec<&'static str> {
    ALL.iter().filter_map(|(name, test)| test(&stage()).err().map(|_| *name)).collect()
}

#[test]
fn the_fake_desktop_keeps_the_contract() {
    for manner in [Manner::Handled, Manner::Promised, Manner::Quiet] {
        for (name, test) in ALL {
            if let Err(why) = test(&Form::new(manner)) {
                panic!("{name} ({manner:?}): {why}");
            }
        }
    }
}

/// A form of which this control works only in front.
fn shy(name: &'static str) -> Form {
    let mut form = Form::new(Manner::Handled);
    form.1.push(name);
    let hide = |w: &mut Widget| w.shy = w.control.label == name;
    form.0.world().apps[0].widgets.iter_mut().for_each(hide);
    form
}

/// The front is lent for it, as the engine does, and goes back.
#[test]
fn what_works_only_in_front_keeps_the_contract() {
    for name in ["Name", "News", "Plan", "Volume", "Go", "Before", "Rise"] {
        assert_eq!(failing(|| shy(name)), [""; 0], "{name}");
        // Only where the platform says so beforehand.
        let unnamed = || Form(shy(name).0, vec!["Another"]);
        assert!(!failing(unnamed).is_empty(), "{name}");
    }
}

/// An agent couldn't use what takes longer, and the person's app has to be back.
#[test]
fn what_takes_the_front_for_too_long_or_keeps_it_is_caught() {
    let faulty = |sluggish, clings| {
        let form = shy("Plan");
        (form.0.world().sluggish, form.0.world().clings) = (sluggish, clings);
        form
    };
    for (sluggish, clings) in [(300, 0), (0, 100)] {
        let caught = failing(|| faulty(sluggish, clings));
        assert!(caught.contains(&"options close without a pick"), "{sluggish} {clings}: {caught:?}");
    }
}

#[test]
fn a_platform_that_says_more_than_it_knows_is_caught() {
    let losing = || {
        let form = Form::new(Manner::Promised);
        form.0.world().twists.extend((1..20).map(|n| (n, Twist::Drop)));
        form
    };
    assert!(failing(losing).len() >= 6, "{:?}", failing(losing));
    let swapping = || {
        let form = Form::new(Manner::Handled);
        form.0.world().twists.insert(1, Twist::Swap("Something else".into()));
        form
    };
    assert!(!failing(swapping).is_empty());
}

#[test]
fn waiting_takes_no_time_here() {
    let form = Form::new(Manner::Quiet);
    let app = form.0.find("Contract").unwrap();
    let hour = Moment(Duration::from_secs(3600));
    assert!(form.0.events(&app, hour).is_empty());
    assert_eq!(form.0.now(), hour);
}

#[test]
fn mischief_is_drawn_at_random_and_the_same_again() {
    let app = apps::form(1);
    let draw = |seed| {
        let mut chance = Chance(seed);
        (0..2000).map(|_| Mischief::any(&mut chance, &app)).collect::<Vec<_>>()
    };
    let all = draw(1);
    assert_eq!(all, draw(1));
    assert_ne!(all, draw(2));
    // It lies, hangs, drops, delays and reorders.
    let some = |is: fn(&Mischief) -> bool| assert!(all.iter().filter(|m| is(m)).count() > 10);
    some(|m| matches!(m, Mischief::Echo(_)));
    some(|m| matches!(m, Mischief::Act(_, Twist::Swap(_))));
    some(|m| matches!(m, Mischief::Act(_, Twist::Hang { .. })));
    some(|m| matches!(m, Mischief::HungRead(_)));
    some(|m| matches!(m, Mischief::Act(_, Twist::Drop)));
    some(|m| matches!(m, Mischief::Act(_, Twist::Delay(_))));
    some(|m| matches!(m, Mischief::LateEvent(..)));
    some(|m| matches!(m, Mischief::Coming(_)));
}

/// Fifteen is the most; every one more is work for every platform.
#[test]
fn the_interface_is_small() {
    let text = include_str!("../../engine/src/hands.rs");
    let (_, after) = text.split_once("pub trait Hands").unwrap();
    let (body, _) = after.split_once("\n}").unwrap();
    assert_eq!(body.matches("\n    fn ").count(), 14);
}

/// What is wrong with a platform.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    /// Reads and menus take as long as they like.
    Patient,
    /// It asks the app whether it is in front before it gives the front back.
    AsksTheApp,
    /// It says the front is back because it asked for that, whatever the system says.
    SaysSoItself,
    /// It takes whoever is in front for the person's app.
    KeepsNoRecord,
    /// What it pressed is gone, so it says that it never was there.
    ForgetsWhatItDid,
}

struct Faulty(Form, Fault);

impl Faulty {
    fn until(&self, until: Moment) -> Moment {
        if self.1 == Fault::Patient { self.now() + LONGEST_CALL } else { until }
    }

    /// What the contract tests say of it.
    fn caught(fault: Fault) -> Vec<String> {
        let run = |test: hands::contract::Test| test(&Faulty(Form::new(Manner::Promised), fault)).err();
        ALL.iter().filter_map(|(name, test)| run(*test).map(|why| format!("{name}: {why}"))).collect()
    }
}

impl Stage for Faulty {
    fn hands(&self) -> &dyn Hands {
        self
    }
    fn told(&self) -> Vec<String> {
        self.0.told()
    }
    fn front(&self) -> Option<u64> {
        Stage::front(&self.0)
    }
}

impl Hands for Faulty {
    fn now(&self) -> Moment {
        self.0.0.now()
    }
    fn apps(&self) -> Vec<App> {
        self.0.0.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        self.0.0.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.0.0.read(app, scope, self.until(until))
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.0.0.menu(app, which, self.until(until))
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        let gone = permit.action().control().is_some_and(|c| c.label == "Shut");
        let done = self.0.0.act(permit, until);
        if self.1 == Fault::ForgetsWhatItDid && gone { Err(Trouble::Gone) } else { done }
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.0.0.events(app, until)
    }
    fn person(&self) -> Person {
        let mut person = self.0.0.person();
        match self.1 {
            Fault::SaysSoItself if self.0.0.world().clings == 0 => person.front.app = person.front.theirs,
            Fault::KeepsNoRecord => person.front.theirs = person.front.app,
            _ => {}
        }
        person
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.0.0.awaits(app, page);
    }
    fn give_back(&self) {
        let app = self.find("Contract").unwrap();
        let answers = || self.read(&app, Scope::Visible, self.now() + Duration::from_millis(1)).is_ok();
        if self.1 != Fault::AsksTheApp || answers() {
            self.0.0.give_back();
        }
    }
}

#[test]
fn a_platform_that_waits_longer_than_it_is_told_is_caught() {
    let caught = Faulty::caught(Fault::Patient);
    assert_eq!(caught, ["reading an app that hangs is over when it has to be: reading: 250ms became 1.5s"]);
}

#[test]
fn a_platform_that_asks_the_app_who_is_in_front_is_caught() {
    let caught = Faulty::caught(Fault::AsksTheApp);
    let [one] = caught.as_slice() else { panic!("{caught:?}") };
    assert!(
        one.starts_with("the front goes back on time from an app that hangs: giving the front back"),
        "{one}"
    );
    assert!(one.contains("the platform says Some(1), and it is Some(1), not 99"), "{one}");
}

#[test]
fn a_platform_whose_word_is_not_the_systems_is_caught() {
    let caught = Faulty::caught(Fault::SaysSoItself);
    assert!(caught.iter().any(|c| c.contains("the platform says Some(99), and it is Some(1)")), "{caught:?}");
    let caught = Faulty::caught(Fault::KeepsNoRecord);
    assert!(caught.iter().any(|c| c.contains("the person's app is 99, not Front")), "{caught:?}");
}

#[test]
fn a_platform_that_forgets_what_it_did_is_caught() {
    let caught = Faulty::caught(Fault::ForgetsWhatItDid);
    let [one] = caught.as_slice() else { panic!("{caught:?}") };
    assert!(one.contains("it was done, and the answer says that nothing was: Err(Gone)"), "{one}");
}

#[test]
fn an_app_that_hangs_does_nothing_until_it_is_back() {
    let form = Form::new(Manner::Promised);
    let app = form.0.find("Contract").unwrap();
    form.0.world().by_itself(1, Duration::from_millis(10), Does::Nap(1000));
    form.0.world().by_itself(1, Duration::from_millis(20), Does::Record("first".into()));
    form.0.world().by_itself(1, Duration::from_millis(30), Does::Record("second".into()));
    form.0.pass(Duration::from_millis(50));
    let read = |ms| form.0.read(&app, Scope::Whole, form.0.now() + Duration::from_millis(ms));
    assert!(matches!(read(900), Err(Trouble::Hung)));
    assert_eq!(form.0.now(), Moment(Duration::from_millis(950)));
    assert!(form.told().is_empty());
    // It comes back within the time given.
    read(100).unwrap();
    assert_eq!(form.told(), ["first", "second"]);
}
