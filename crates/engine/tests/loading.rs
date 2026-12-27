//! A page that isn't there yet, or not all of it, is never passed off as the whole window.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;

use std::collections::BTreeSet;
use std::time::Duration;

use common::Desk;
use engine::guard::Verdict;
use engine::rules::{What, Where};
use every::*;
use hands::fake::{Does, FakeApp, w};
use hands::{Action, Kind, Moment, Role, View};
use serde_json::json;

const LATE: &str = "Your balance is 12";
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
        let mut all = vec![format!("{:?}", asks(view, action.clone())).replace(CUT, "").replace(LOADS, "")];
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
            milder.extend((loading != cut).then(|| name.clone()));
        }
    }
    assert!(differ > 100, "{differ}");
    fails("another answer than for a window that was cut", &milder);
}

const CUT: &str = ". The window has more in it than could be read";
const LOADS: &str = ". Its page is still loading, so not all of it is there yet";
