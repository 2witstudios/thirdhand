//! Trial: a paper in a page of Safari that isn't told now and then. Is it Safari that doesn't tell it, and does our reading set that off?

use std::time::Duration;

use engine::Call;
use engine::rules::{Caller, Level};
use hands::{App, Hands, LONGEST_CALL, Scope, View};
use mac_hands::{Mac, clock};
use serde_json::json;

use super::pages::{NEXT, SENT};
use super::says_no::{Person, pause, words};
use super::{Trial, papers};

fn told(view: &View) -> bool {
    view.controls.iter().any(|c| words(c).contains("Inner paper"))
}

fn run(app: &App) -> i32 {
    i32::try_from(app.run).unwrap()
}

impl Trial {
    /// Goes to this page and asks nothing of the browser until 5 s after it got the paper.
    fn go_blind(&mut self, name: &str) -> Option<(App, View)> {
        SENT.lock().unwrap().take();
        *NEXT.lock().unwrap() = Some(self.address(name));
        let end = clock::now() + Duration::from_secs(15);
        while SENT.lock().unwrap().is_none() {
            if clock::now() > end {
                println!("       the paper wasn't asked for");
                break;
            }
            pause(50);
        }
        pause(5000);
        self.read()
    }

    pub(super) fn missing(&mut self) {
        let mut shown = false;
        let mut counts = std::collections::BTreeMap::new();
        for round in 0..10 {
            for blind in [false, true] {
                for name in ["pdf-frame", "pdf-frame-none", "pdf-object", "pdf-embed", "pdf-same"] {
                    println!("\n       ## round {round}, blind {blind}, {name}");
                    let from = clock::now();
                    let seen = if blind { self.go_blind(name) } else { self.go(name) };
                    let Some((app, view)) = seen else {
                        self.bad(name, "it couldn't be read".into());
                        continue;
                    };
                    let there = told(&view);
                    println!(
                        "       told {there}, after {:?}, loading {}",
                        clock::now().since(from),
                        view.loading
                    );
                    let count: &mut (u32, u32) = counts.entry((blind, name)).or_default();
                    count.0 += 1;
                    count.1 += u32::from(!there);
                    if !there {
                        self.is_missing(name, &app, &view);
                    } else if !shown {
                        shown = true;
                        println!("       plain read: {}", papers::print(run(&app), true));
                    }
                }
            }
        }
        for ((blind, name), (all, not)) in counts {
            println!("       COUNT blind {blind}, {name}: missing {not} of {all}");
        }
    }

    fn is_missing(&mut self, name: &str, app: &App, view: &View) {
        let from = clock::now();
        println!("       MISSING, plain read finds it: {}", papers::print(run(app), true));
        let new = Mac::default().read(app, Scope::Whole, clock::now() + LONGEST_CALL);
        println!("       MISSING, a new reader finds it: {:?}", new.as_ref().map(told));
        for c in view.controls.iter().filter(|c| c.in_page()) {
            println!("       {} {:?}", c.line(), c.place.told());
        }
        let person = Person::default();
        let call = Call { caller: Caller::at(Level::Full), person: &person, cancelled: &|| false };
        let look = self.engine.look(&call, Some(self.browser), None, None).text;
        println!("       the agent hears: {}", look.replace('\n', " | "));
        for key in ["space", "x"] {
            let (did, _, text) = self.does(self.never(), &json!([{ "do": "press", "target": key }]));
            println!("       never, {key}: {did:?} {}", text.replace('\n', " | "));
            let (did, asked, _) = self.does(self.asks(), &json!([{ "do": "press", "target": key }]));
            println!("       ask, {key}: {did:?} {asked:?}");
        }
        let later = self.until(15_000, told).is_some();
        println!("       MISSING, told later: {later}, {:?}", clock::now().since(from));
        if later {
            return;
        }
        println!("       MISSING, plain read finds it then: {}", papers::print(run(app), false));
        let again = self.go_blind(name).is_some_and(|(_, v)| told(&v));
        println!("       MISSING, told after a reload that nobody read: {again}");
    }
}
