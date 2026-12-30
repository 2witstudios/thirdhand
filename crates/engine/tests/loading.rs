//! A page that isn't there yet, or not all of it, is never passed off as the whole window.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;

use std::collections::BTreeSet;
use std::time::Duration;

use common::Desk;
use engine::guard::{Ask, Question, Said, Verdict};
use engine::rules::{What, Where};
use every::*;
use hands::fake::{Does, FakeApp, w};
use hands::{Action, Control, Id, Kind, Moment, Role, View};
use serde_json::json;

const LATE: &str = "Your balance is 12";
const MISSING: &str =
    "A window of this app has no page that can be read, so there may be more in it than is told here.";
const SAYS: &str = "The page is still loading, so not all of it is there. Look again in a moment.";

/// A browser on a page. Its button brings another text at once, and what is late after so many milliseconds.
fn browser(ms: u64) -> Desk {
    let hidden = |says: &str| {
        let mut text = w(Role::Text, says).at(SHOP);
        text.hidden = true;
        text
    };
    let late = Does::Later(ms, Box::new(Does::Show(5, true)));
    let go = w(Role::Button, "Refresh").at(SHOP).does(vec![Does::Load(ms), Does::Show(4, true), late]);
    let widgets =
        vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(SHOP), go, hidden("News"), hidden(LATE)];
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::keeps([common::allows("unclear", Some(What::Unclear), Where::AnySite)]);
    desk
}

fn look(desk: &Desk, filter: Option<&str>) -> String {
    desk.engine.look(&desk.call(), Some("App"), None, filter).text
}

#[test]
fn a_look_says_that_the_page_is_still_loading() {
    let desk = browser(0);
    for filter in [None, Some("refresh"), Some("balance")] {
        desk.fake.world().apps[0].loads = Moment(Duration::from_secs(3_600));
        let text = look(&desk, filter);
        assert!(text.contains(SAYS) && !text.contains("than was read"), "{filter:?}: {text}");
        assert_eq!(text.contains("Nothing matches"), filter == Some("balance"), "{text}");
        desk.fake.world().apps[0].loads = Moment::default();
        assert!(!look(&desk, filter).contains("still loading"), "{filter:?}");
    }
    // The same for a window with more in it than is ever read. A filter reads no more of it.
    desk.fake.world().apps[0].cut = true;
    for filter in [None, Some("balance")] {
        let text = look(&desk, filter);
        assert!(text.contains("The window has more in it than was read.") && !text.contains(SAYS), "{text}");
    }
    // Not even its window may be there.
    let desk = browser(0);
    desk.fake.world().apps[0].widgets.clear();
    desk.fake.world().apps[0].loads = Moment(Duration::from_secs(3_600));
    assert!(look(&desk, None).contains(SAYS));
}

/// A page that is missing for good is said to be, however long ago it went. Nobody waits for it.
#[test]
fn a_look_says_that_a_page_is_missing() {
    let desk = browser(0);
    assert!(!look(&desk, None).contains(MISSING));
    let window = desk.fake.world().apps[0].widgets[0].control.id;
    desk.fake.world().apps[0].pageless = vec![(window, None)];
    desk.fake.pass(Duration::from_secs(3_600));
    for filter in [None, Some("refresh"), Some("balance")] {
        let text = look(&desk, filter);
        assert!(text.contains(MISSING) && !text.contains(SAYS), "{filter:?}: {text}");
    }
    let from = desk.fake.world().now;
    let out = desk.act("App", &json!([{"do": "click", "target": "Refresh"}]));
    assert!(out.text.contains(MISSING), "{}", out.text);
    assert!(desk.fake.world().now.since(from) < Duration::from_secs(5), "it was waited for");
}

/// After a step what it brings is waited for, but not for ever: some pages never say that they are done.
#[test]
fn a_page_that_a_step_brings_is_waited_for() {
    for (ms, comes) in [(300, true), (1_500, true), (60_000, false)] {
        let desk = browser(ms);
        let out = desk.act("App", &json!([{"do": "click", "target": "Refresh"}]));
        assert_eq!(out.text.contains(LATE), comes, "{ms}: {}", out.text);
        assert_eq!(out.text.contains(SAYS), !comes, "{ms}: {}", out.text);
    }
}

/// A browser that was just asked for its page, which comes after so many milliseconds, `loads` or not until then.
fn first(ms: u64, loads: bool) -> Desk {
    let mut name = w(Role::Field, "Full name").at(SHOP);
    name.hidden = true;
    let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "Shop"), name]);
    app.app.kind = Kind::Browser;
    let desk = Desk::new(vec![app]);
    let mut world = desk.fake.world();
    world.by_itself(1, Duration::from_millis(ms), Does::Show(2, true));
    world.apps[0].loads = Moment(Duration::from_millis(if loads { ms } else { 0 }));
    drop(world);
    desk
}

/// The first step on a page that nobody has read yet doesn't fail because the page isn't there.
#[test]
fn a_control_is_looked_for_while_its_page_loads() {
    let steps = json!([{"do": "type", "target": "Full name", "text": "Ana"}]);
    for (ms, loads, comes) in [
        (400, false, true),
        (1_500, false, false),
        (1_500, true, true),
        (6_000, true, true),
        (9_900, true, true),
        (60_000, true, false),
    ] {
        let desk = first(ms, loads);
        let out = desk.act("App", &steps);
        assert_eq!(common::confirmed(&out) == 1, comes, "{ms} {loads}: {}", out.text);
        assert_eq!(out.text.contains(SAYS), ms == 60_000, "{ms} {loads}: {}", out.text);
        // Nobody is asked about a website that can't be told only because it isn't there yet.
        assert_eq!(desk.person.asked.lock().unwrap().is_empty(), comes, "{ms} {loads}");
        // It is there as soon as the page is, and a page that never ends isn't waited for for ever.
        let took = desk.fake.world().now.0.as_millis();
        assert!(took < 12_000 && (!comes || took < u128::from(ms) + 1_000), "{ms} {loads}: {took}");
    }
}

/// Nor does a `wait` ask while the page is on its way.
#[test]
fn a_wait_asks_nothing_about_a_page_that_is_still_loading() {
    let desk = first(6_000, true);
    let out = desk.act("App", &json!([{"do": "wait", "target": "Full name", "seconds": 20}]));
    assert_eq!((common::confirmed(&out), desk.person.asked.lock().unwrap().len()), (1, 0), "{}", out.text);
}

/// What comes just after its page has said that it is done isn't taken for a page that never came.
#[test]
fn a_wait_gives_a_page_a_moment_after_it_has_loaded() {
    let desk = first(3_000, true);
    desk.fake.world().apps[0].loads = Moment(Duration::from_millis(2_700));
    let out = desk.act("App", &json!([{"do": "wait", "target": "Full name", "seconds": 20}]));
    assert_eq!((common::confirmed(&out), desk.person.asked.lock().unwrap().len()), (1, 0), "{}", out.text);
}

/// However long the person thinks about the website, its page then has its time, whether it says that it is loading or not.
#[test]
fn a_question_takes_nothing_from_the_time_a_page_has() {
    struct Slow(std::sync::Arc<hands::fake::Fake>, u64, bool);
    impl Ask for Slow {
        fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
            self.0.pass(Duration::from_secs(30));
            let mut world = self.0.world();
            let comes = Duration::from_millis(self.1);
            world.apps[0].loads = if self.2 { world.now + comes } else { Moment::default() };
            world.by_itself(1, comes, Does::Show(2, true));
            Said::Once
        }
    }
    for (ms, loads) in [(300, false), (4_000, true)] {
        let mut desk = first(3_600_000, false);
        // Whose page it is can be told, and it isn't one that was allowed.
        desk.fake.world().apps[0].widgets.push(w(Role::Text, "Welcome").at(SHOP));
        desk.caller.kept.retain(|rule| rule.id != "site");
        let person = Slow(desk.fake.clone(), ms, loads);
        let call = engine::Call { person: &person, ..desk.call() };
        let steps = json!([{"do": "type", "target": "Full name", "text": "Ana"}]);
        let out = desk.engine.act(&call, "App", &steps);
        assert_eq!(common::confirmed(&out), 1, "{ms}: {}", out.text);
    }
}

/// Another text on a page that is still loading isn't its answer yet.
#[test]
fn waiting_goes_on_while_the_page_is_loading() {
    let steps = json!([{"do": "click", "target": "Refresh"}, {"do": "wait", "target": LATE, "seconds": 20}]);
    let out = browser(9_000).act("App", &steps);
    assert_eq!(common::confirmed(&out), out.receipts.len(), "{}", out.text);
    assert_eq!(out.receipts.len(), 2);
}

/// For the guard it is a window that wasn't read whole: whatever isn't there yet could say something against the step.
#[test]
fn loading_counts_as_not_read_whole() {
    let tables = WHATS.map(|what| never(&[Some(what)], Where::AnyApp));
    let says = |view: &View, action: Action, name: &str| {
        let mut all = vec![format!("{:?}", asks(view, action.clone()))];
        for says in [CUT, LOADS, MISSES] {
            all[0] = all[0].replace(says, "");
        }
        all.extend(tables.iter().map(|t| match judge(t, view, action.clone()) {
            Verdict::Go(_) => "goes".to_owned(),
            Verdict::Ask(_) => "asks".to_owned(),
            Verdict::Never(no) => format!("{no:?}"),
        }));
        assert!(all.len() > 7, "{name}");
        all
    };
    let mut milder = BTreeSet::new();
    let mut differ = 0;
    for (i, name) in NAMES.iter().enumerate().filter(|(i, _)| i % 7 == 0) {
        let c = named([Role::Button, Role::Link, Role::Tab][i / 7 % 3], name);
        for view in [plain(&[text(4, "Up to date")], &c), dialog(&[text(4, "Up to date")], &c)] {
            let press = || Action::Press(c.clone());
            let loading = says(&View { loading: true, ..view.clone() }, press(), name);
            let cut = says(&View { cut: true, ..view.clone() }, press(), name);
            differ += usize::from(cut != says(&view, press(), name));
            let missing =
                says(&View { pageless: vec![(view.controls[0].id, None)], ..view.clone() }, press(), name);
            milder.extend((missing != cut).then(|| name.clone()));
            milder.extend((loading != cut).then(|| name.clone()));
        }
    }
    assert!(differ > 100, "{differ}");
    fails("another answer than for a window that was cut", &milder);
}

const CUT: &str = ". The window has more in it than could be read";
const MISSES: &str = ". A window of the app has no page that can be read, so there may be more in it";
const LOADS: &str = ". Its page is still loading, so not all of it is there yet";

/// Beside a page that shows nothing and can't be told, as browsers keep one. If a page is missing in its window it could be
/// that one, so it stays there, as it does in a window that wasn't read whole. In another window it goes as ever.
#[test]
fn an_empty_page_stays_where_a_page_is_missing() {
    let told = |missing: Option<usize>, cut: bool| {
        let widgets = vec![
            w(Role::Window, "Shop"),
            w(Role::Page, "Shop").at(SHOP),
            w(Role::Button, "Refresh").at(SHOP),
            w(Role::Page, "").at(""),
            w(Role::Window, "Notes"),
            w(Role::Button, "Sort"),
        ];
        let mut app = FakeApp::new(1, "App", widgets);
        app.app.kind = Kind::Browser;
        app.pageless = missing.map(|at| (app.widgets[at].control.id, None)).into_iter().collect();
        app.cut = cut;
        let desk = Desk::new(vec![app]);
        let text = look(&desk, None);
        (text.contains("a page whose website can't be told"), desk.person.asked.lock().unwrap().len())
    };
    let (whole, cut) = (told(None, false), told(None, true));
    assert!(whole == (false, 0) && cut == (true, 1), "{whole:?} {cut:?}");
    assert_eq!(told(Some(0), false), cut);
    assert_eq!(told(Some(4), false), whole);
}

/// A missing page makes the guard as strict in its own window as one that wasn't read whole, wherever that window stands,
/// and changes nothing in the app's others. In a browser every window is read for each step, so there it counts in all.
#[test]
fn a_missing_page_counts_in_its_own_window() {
    let part = |id: u64, depth: u8, role: Role, label: &str| Control {
        place: hands::Place::App,
        ..at(id, depth, role, label)
    };
    let (window, other) = (Id(1), Id(20));
    let (mut elsewhere, mut milder, mut differ) = (BTreeSet::new(), BTreeSet::new(), 0);
    let mut browsers = 0;
    for name in NAMES.iter().step_by(7) {
        let c = part(IT, 1, Role::Button, name);
        // Not so small that it may be a question about what is behind it, which is read with it then.
        let lines = (30..80).map(|id| part(id, 1, Role::Text, "Up to date"));
        let this: Vec<Control> =
            [part(1, 0, Role::Window, "Shop")].into_iter().chain(lines).chain([c.clone()]).collect();
        let that = [part(20, 0, Role::Window, "Notes"), part(21, 1, Role::Text, "Summer")];
        for controls in [[&this[..], &that].concat(), [&that[..], &this].concat()] {
            let view = View { controls, ..View::default() };
            let says = |view: &View, kind: Kind| {
                let said = ASKS.with(|t| judge_in(kind, t, view, Action::Press(c.clone())));
                [CUT, MISSES].iter().fold(format!("{said:?}"), |all, says| all.replace(says, ""))
            };
            let missing = |id: Id| View { pageless: vec![(id, None)], ..view.clone() };
            let whole = says(&view, Kind::Ordinary);
            elsewhere.extend((says(&missing(other), Kind::Ordinary) != whole).then(|| name.clone()));
            let cut = says(&View { controls: this.to_vec(), cut: true, ..View::default() }, Kind::Ordinary);
            let alone = View { controls: this.to_vec(), pageless: vec![(window, None)], ..View::default() };
            milder.extend((says(&alone, Kind::Ordinary) != cut).then(|| name.clone()));
            milder.extend((says(&missing(window), Kind::Ordinary) != cut).then(|| name.clone()));
            differ += usize::from(cut != whole);
            // In a browser either window's counts.
            let mut page = view.clone();
            page.controls
                .iter_mut()
                .filter(|c| c.depth > 0)
                .for_each(|c| c.place = hands::Place::page(SHOP, None));
            let strict = says(&View { pageless: vec![(other, None)], ..page.clone() }, Kind::Browser);
            let cut = says(&View { cut: true, ..page.clone() }, Kind::Browser);
            browsers += usize::from(cut != says(&page, Kind::Browser));
            milder.extend((strict == says(&page, Kind::Browser) && cut != strict).then(|| name.clone()));
        }
    }
    // A dialog in a window of its own can be about what is behind it.
    let c = part(IT, 1, Role::Button, "Frobnicate");
    let dialog = [part(1, 0, Role::Dialog, "Shop"), c.clone(), part(20, 0, Role::Window, "Notes")];
    let view = View { controls: dialog.to_vec(), ..View::default() };
    let says = |view: &View| {
        ASKS.with(|t| format!("{:?}", judge_in(Kind::Ordinary, t, view, Action::Press(c.clone()))))
    };
    assert!(!says(&view).contains(MISSES), "{}", says(&view));
    let behind = View { pageless: vec![(other, None)], ..view };
    assert!(says(&behind).contains(MISSES), "{}", says(&behind));
    assert!(differ > 100 && browsers > 100, "{differ} {browsers}");
    fails("another answer because of another window", &elsewhere);
    fails("another answer than for a window that was cut", &milder);
}
