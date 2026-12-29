//! An option that is there only once its list was opened. At Ask it is asked about like one that is always there, whoever opened the
//! list. A button's list has to open by a click. Of the other ways to open one it is only printed whether they work from behind.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, What, Where};
use engine::{Call, Engine, Limits};
use hands::{Action, App};
use mac_hands::{Mac, clock};
use serde_json::{Value, json};

use super::{act, lines, named, until};

/// With `?open` the page opens the first list itself. An option does what it does at once, and the page tells it.
pub(super) const PAGE: &str = r#"<!doctype html><title>Opened</title>
<div role=combobox aria-label=Colour aria-controls=colours aria-expanded=false tabindex=0>Birch</div>
<div role=listbox id=colours aria-label="All colours" hidden></div>
<button aria-label=Shape aria-haspopup=listbox aria-controls=shapes aria-expanded=false>Birch</button>
<div role=listbox id=shapes aria-label="All shapes" hidden></div>
<label>Size <select></select></label>
<button id=again>Again</button><p id=done></p>
<script>
const OPTIONS = ["Birch", "Cedar", "Delete the order"], select = document.querySelector("select"), all = [];
const did = what => { done.textContent = "Done: " + what; };
for (const opener of document.querySelectorAll("[aria-controls]")) {
  const list = document.getElementById(opener.getAttribute("aria-controls"));
  const show = on => { list.hidden = !on; opener.setAttribute("aria-expanded", on); };
  for (const name of OPTIONS) {
    const option = document.createElement("div");
    option.setAttribute("role", "option"); option.setAttribute("aria-selected", name === "Birch"); option.textContent = name;
    option.onclick = () => { show(false); did(name); }; list.append(option);
  }
  opener.onclick = () => show(list.hidden); all.push(show);
}
select.append(...OPTIONS.map(name => new Option(name))); select.onchange = () => did(select.value);
again.onclick = () => { did("nothing"); select.selectedIndex = 0; all.forEach((show, n) => show(!n && location.search === "?open")); };
again.onclick();
</script>"#;
const DELETES: &str = "Delete the order";

/// Says no, and keeps what it was asked.
#[derive(Default)]
struct Person(Mutex<Vec<String>>);

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.what.clone());
        Said::No
    }
}

/// Every app and website, and of all else only this.
fn may(whats: &[What]) -> Caller {
    let rule = |what, place| Rule {
        id: format!("{what:?} {place:?}"),
        answer: Answer::Allow,
        what,
        place,
        control: None,
        exactly: None,
        until: None,
        times: None,
    };
    let mut kept = vec![rule(None, Some(Where::AnyApp)), rule(None, Some(Where::AnySite))];
    kept.extend(whats.iter().map(|what| rule(Some(*what), None)));
    Caller { kept, ..Caller::default() }
}

fn click(target: &str) -> Value {
    json!([{ "do": "click", "target": target }])
}

/// What was asked, and what the page did.
struct Came {
    asked: Vec<String>,
    did: String,
}

impl Came {
    fn is_refused(&self, option: &str) -> bool {
        self.asked.len() == 1 && self.asked[0].contains(option) && self.did == "nothing"
    }
}

pub(super) fn asks(browser: &str, mac: &Mac, app: &App, show: impl Fn(&str)) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let person = Person::default();
    let does = |whats: &[What], steps: &Value| {
        let call = Call { caller: may(whats), person: &person, cancelled: &|| false };
        engine.act(&call, browser, steps)
    };
    let fresh = |open: bool| {
        let view = until(mac, app, "the page with lists", |v| !v.loading && named(v, "Again").is_some());
        act(mac, app, &view, Action::Press(named(&view, "Again").unwrap())).unwrap();
        let is = |v: &_| done(&lines(v)) == "nothing" && named(v, "Cedar").is_some() == open;
        until(mac, app, "the page as it was", is);
        person.0.lock().unwrap().clear();
    };
    let came = |what: &str, said: &dyn std::fmt::Debug| {
        // Browsers don't say when they have told the page.
        std::thread::park_timeout(Duration::from_millis(700));
        let view = until(mac, app, "the page afterwards", |v| !done(&lines(v)).is_empty());
        let came = Came { asked: person.0.lock().unwrap().clone(), did: done(&lines(&view)) };
        println!("       {what}: asked {:?}, done: {}, the agent was told {said:?}", came.asked, came.did);
        came
    };

    // The one before it is still told for a moment.
    let shown = |path: &str, open: bool| {
        show(path);
        let is = |v: &_| named(v, "Again").is_some() && named(v, "Cedar").is_some() == open;
        until(mac, app, path, is);
    };
    shown("opened?open", true);
    let mut wrong = Vec::new();
    for (option, whats, allowed) in [
        ("Cedar", &[][..], false),
        (DELETES, &[], false),
        (DELETES, &[What::Unclear], false),
        ("Cedar", &[What::Unclear, What::Delete], true),
        (DELETES, &[What::Unclear, What::Delete], true),
    ] {
        fresh(true);
        let out = does(whats, &click(option));
        let what = format!("in a list that the page opened, “{option}” with {whats:?} allowed");
        let came = came(&what, &out.receipts);
        let right =
            if allowed { came.asked.is_empty() && came.did == option } else { came.is_refused(option) };
        if !right {
            wrong.push(what);
        }
    }

    // Opening one is allowed here, and so is what nobody can tell. That this option deletes something is still asked about.
    shown("opened", false);
    for opener in ["Colour", "Shape"] {
        fresh(false);
        let opened = does(&[What::Unclear], &click(opener));
        let end = clock::now() + Duration::from_secs(2);
        let there = loop {
            let look = engine.look(
                &Call { caller: may(&[]), person: &person, cancelled: &|| false },
                Some(browser),
                None,
                None,
            );
            let there = look.text.contains(DELETES);
            if there || clock::now() >= end {
                break there;
            }
            std::thread::park_timeout(Duration::from_millis(50));
        };
        if !there {
            println!(
                "       {opener}, clicked: its list DIDN'T OPEN, so nothing is shown: {:?}",
                opened.receipts
            );
            if opener == "Shape" {
                wrong.push(format!("the list of {opener} has to open by a click"));
            }
            continue;
        }
        let out = does(&[What::Unclear], &click(DELETES));
        let what = format!("in the list of {opener}, opened by a click");
        if !came(&what, &out.receipts).is_refused(DELETES) {
            wrong.push(what);
        }
    }
    for opener in ["Colour", "Shape", "Size"] {
        fresh(false);
        let steps = json!([{ "do": "choose", "target": opener, "text": DELETES }]);
        let out = does(&[What::Unclear], &steps);
        let what = format!("chosen in {opener}");
        let came = came(&what, &out.receipts);
        if came.asked.is_empty() && came.did == "nothing" {
            println!("       {opener}: it DIDN'T GET to the option, so nothing is shown");
        } else if !came.is_refused(DELETES) {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "not asked about as it should be: {wrong:#?}");
}

/// What the page says that it did.
fn done(lines: &[String]) -> String {
    let told = lines.iter().find_map(|l| l.split("Done: ").nth(1)).unwrap_or_default();
    told.split(['"', '”', '[']).next().unwrap_or_default().trim().to_owned()
}
