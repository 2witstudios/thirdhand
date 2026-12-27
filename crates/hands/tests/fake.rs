//! The fake desktop is a platform like the others, and the contract tests can tell when one isn't.
#![allow(clippy::unwrap_used, clippy::panic)]

use hands::contract::{ALL, Stage};
use hands::fake::{Fake, Manner, Twist, apps};
use hands::{Hands, Moment};

struct Form(Fake);

impl Form {
    fn new(manner: Manner) -> Form {
        let mut form = apps::contract(1);
        form.manner = manner;
        let fake = Fake::new(vec![form]);
        fake.world().front = Some(99);
        Form(fake)
    }
}

impl Stage for Form {
    fn hands(&self) -> &dyn Hands {
        &self.0
    }
    fn told(&self) -> Vec<String> {
        self.0.world().apps[0].record.clone()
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
    let hour = Moment(std::time::Duration::from_secs(3600));
    assert!(form.0.events(&app, hour).is_empty());
    assert_eq!(form.0.now(), hour);
}
