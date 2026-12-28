//! Clicks on a page through the engine, which has the front for less long than the other tests take, and says how long. The page tells
//! whether it did what it should, and whether what lies over something heard a click.

use std::collections::BTreeMap;
use std::sync::Arc;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{Action, App};
use mac_hands::Mac;
use serde_json::json;

use super::super::{act, named};
use super::{book, hits, pause, read};

struct Nobody;
static BROWSER: std::sync::OnceLock<String> = std::sync::OnceLock::new();

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        panic!("asked: {}", question.what)
    }
}

/// How often each is done. More when it is measured.
fn times() -> usize {
    std::env::var("THIRDHAND_TIMES").map_or(2, |n| n.parse().unwrap())
}

/// What came of one kind of click.
#[derive(Default)]
struct Count {
    clicked: usize,
    /// Those that were refused because the page hadn't answered.
    silent: usize,
    /// Those that what lies over it heard.
    wrong: u32,
}

/// Clicks this so many times, each time after `before`, which says how long the page then needs.
fn click(mac: &Mac, app: &App, what: &str, name: &str, before: &dyn Fn() -> u64) -> Count {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let (mut count, mut lent, mut took, mut said) = (Count::default(), 0, Vec::new(), BTreeMap::new());
    for n in 0..times() {
        // The one that is on isn't clicked again.
        let name = if name == "Own" { ["Own two", "Own one"][n % 2] } else { name };
        let was = read(mac, app);
        let long = before();
        let call = Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false };
        let out = engine.act(&call, BROWSER.get().unwrap(), &json!([{"do": "click", "target": name}]));
        pause(300 + long);
        let is = read(mac, app);
        count.clicked += usize::from(book(&is).0 > book(&was).0);
        count.wrong += hits(&is) - hits(&was);
        lent += out.borrowed.len();
        took.extend(out.borrowed.iter().map(|b| b.took.as_millis()));
        // Without its times and numbers it is the same each time.
        let words: String =
            format!("{:?}", out.receipts.last()).chars().filter(|c| !c.is_ascii_digit()).take(170).collect();
        count.silent += usize::from(words.contains("the page is busy"));
        *said.entry(words).or_insert(0) += 1;
    }
    took.sort_unstable();
    println!(
        "THROUGH {what}, {name}: clicked {} of {}, {} heard by what lies over it, {} refused as the page is busy; the front lent {lent} times, for {:?} ms in the middle, {:?} at most; {said:?}",
        count.clicked,
        times(),
        count.wrong,
        count.silent,
        took.get(took.len() / 2),
        took.last()
    );
    count
}

pub(in super::super) fn tries(browser: &str, mac: &Mac, app: &App) {
    let _ = BROWSER.set(browser.to_owned());
    super::raw::tells(mac, app);
    if browser == "Safari" {
        return;
    }
    let press = |name: &str| {
        let view = read(mac, app);
        act(mac, app, &view, Action::Press(named(&view, name).unwrap())).unwrap();
    };
    let mut failed = Vec::new();
    for name in ["Shadow button", "Shadow tick", "Row button", "Own"] {
        let count = click(mac, app, "free", name, &|| 0);
        if (count.clicked, count.wrong) != (times(), 0) {
            failed.push(name.to_owned());
        }
    }
    for long in [50, 200, 1000] {
        let busy = || {
            press(&format!("Busy {long}"));
            // It begins 20 ms after that.
            pause(25);
            long
        };
        let what = format!("busy for {long} ms");
        let covered = click(mac, app, &what, "Covered button", &busy);
        let free = click(mac, app, &what, "Shadow button", &busy);
        if covered.wrong + free.wrong > 0 || free.clicked + free.silent != times() {
            failed.push(what);
        }
    }
    for name in ["Cover on focus", "Cover and busy"] {
        let once = || {
            press(name);
            200
        };
        if click(mac, app, name, "Shadow button", &once).wrong > 0 {
            failed.push(name.to_owned());
        }
    }
    // The page names what lies over this one as a thing that stands elsewhere, and then the browser guesses again. Known, in docs/mac.md.
    click(mac, app, "covered by what stands elsewhere", "Under button", &|| 0);
    assert!(failed.is_empty(), "through the engine: {failed:?}");
}
