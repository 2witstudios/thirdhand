//! The browser's own list isn't opened from behind, since it takes the person's keyboard. What a page makes itself still opens.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{Action, Answer, App, Chord, Control, Trouble, View};
use mac_hands::Mac;

use super::{act, lines, until};

/// Pages give their lists other roles, and choices without words. In Safari each of them opens all the same. The choices and
/// comboboxes that are a `<div>` listen for clicks themselves; Pine and Plum don't, and only the document would hear it.
pub(crate) const PAGE: &str = r#"<!doctype html><title>Lists</title><p id=heard>Heard nothing</p>
<select aria-label="Own plain"><option>Birch<option>Cedar</select>
<select aria-label="Own empty"><option value=""></option><option>Cedar</select>
<select aria-label="Own button" role=button aria-haspopup=menu><option>Birch<option>Cedar</select>
<select aria-label="Own link" role=link><option>Birch<option>Cedar</select>
<button aria-label="Page listbox" aria-haspopup=listbox aria-expanded=false>Birch</button>
<button aria-haspopup=menu aria-expanded=false onclick="this.ariaExpanded = true">Page menu</button>
<button aria-haspopup=dialog>Page dialog</button>
<div role=button tabindex=0 aria-haspopup=true aria-expanded=false>Page div</div>
<div role=combobox tabindex=0 aria-label="Page combo" aria-haspopup=listbox aria-expanded=false>Birch</div>
<button type=button role=combobox aria-label="Page select" aria-expanded=false>Birch</button>
<button role=combobox aria-label="Page chooser" aria-haspopup=listbox aria-expanded=false>Birch</button>
<input role=combobox aria-label="Typed input" aria-expanded=false>
<div role=combobox tabindex=0 aria-label="Page pick" aria-expanded=false>Birch</div>
<div id=more role=listbox aria-label=Trees hidden><div role=option>Maple</div></div>
<div role=listbox aria-label=Plains><div role=option>Pine</div><div role=option aria-selected=true>Plum</div></div>
<div role=menu tabindex=0 aria-label="Page keys" aria-activedescendant=first><div role=menuitem id=first>First</div>
<div role=menuitem>Second</div></div>
<div role=menu tabindex=0 aria-label="Page bare"><div role=menuitem>Fourth</div></div>
<div role=group tabindex=0 aria-label="Page around"><div role=menu aria-label=Inner><div role=menuitem>Third</div></div></div>
<script>
for (const e of document.querySelectorAll('#more div, div[role=combobox]')) e.onclick = () => {};
document.onkeydown = e => { heard.textContent = `Heard ${e.key.replace("Arrow", "").toLowerCase()} in ${e.target.ariaLabel}`; };
let times = 0;
document.onclick = e => { more.hidden = false; heard.textContent = `Heard ${e.target.ariaLabel ?? e.target.textContent} ${++times}`; };
</script>"#;

/// It was refused for what it is, and not because something else was in the way.
fn stays_shut(browser: &str, c: &Control, done: &Result<Answer, Trouble>) {
    println!("       {}: {done:?}", c.line());
    let why = ["it opens a menu", "without opening it over the person's work"];
    let refused = matches!(done, Err(Trouble::Cannot(said)) if why.iter().any(|w| said.contains(w)));
    assert!(refused, "{browser}: {} may have opened: {done:?}", c.line());
}

/// What the page shows, by its name or by its words.
fn find(view: &View, name: &str) -> Option<Control> {
    let on_page = || view.controls.iter().filter(|c| c.place.is_page());
    let acts = on_page().find(|c| c.role.acts() && [c.label.as_str(), c.words()].contains(&name));
    acts.or_else(|| on_page().find(|c| c.label == name)).cloned()
}

/// The click that the page heard last: on what, and how many that makes. Nothing if it heard a key since.
fn last_click(view: &View) -> (String, u32) {
    let click = |l: &String| {
        let (on, n) = l.split_once("Heard ")?.1.split('"').next()?.rsplit_once(' ')?;
        Some((on.to_owned(), n.parse().ok()?))
    };
    lines(view).iter().find_map(click).unwrap_or_default()
}

/// The number of that click, if it was on this.
fn clicked(view: &View, name: &str) -> u32 {
    Some(last_click(view)).filter(|(on, _)| on == name).map_or(0, |(_, n)| n)
}

/// Nothing here is to be asked.
struct Nobody;

impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::No
    }
}

/// A press on what doesn't listen itself: what an agent and the hands are told, and whether the page heard it. It is only said
/// here and not judged, since that is the browser's to decide. Plum shows as selected before anybody presses it.
fn says_of_a_plain_one(browser: &str, mac: &Mac, app: &App, name: &str) {
    let after = |before: u32| {
        // As long as a slow page takes, and no error if nothing comes.
        let heard = (0..20).any(|_| {
            std::thread::park_timeout(Duration::from_millis(100));
            clicked(&until(mac, app, "the page", |_| true), name) > before
        });
        if heard { "the page heard it" } else { "THE PAGE DIDN'T HEAR IT" }
    };
    let shown = || until(mac, app, name, |v| find(v, name).is_some());
    let view = shown();
    let (line, before) = (find(&view, name).unwrap().line(), clicked(&view, name));
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let call = Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false };
    let step = serde_json::json!([{ "do": "click", "target": name }]);
    let told = engine.act(&call, browser, &step).text.replace('\n', " / ");
    println!(
        "       PLAIN DIV in {browser}, {line}, an agent's click: {}; it is told: {told}",
        after(before)
    );
    let view = shown();
    let done = act(mac, app, &view, Action::Press(find(&view, name).unwrap()));
    println!(
        "       PLAIN DIV in {browser}, {line}, the hands' press: {}; {done:?}",
        after(clicked(&view, name))
    );
}

pub(crate) fn tries(browser: &str, mac: &Mac, app: &App) {
    // WebKit makes some of a page's things anew just after it is loaded, so two reads have to agree.
    let last = RefCell::new(View::default());
    let calm = |v: &View| v.same(&last.replace(v.clone()));
    let view = until(mac, app, "the page of lists", |v| {
        calm(v) && !v.loading && v.controls.iter().any(|c| c.label == "Page combo")
    });
    let of = |whose: &str| -> Vec<Control> {
        let is = |c: &&Control| c.place.is_page() && c.label.starts_with(whose) && c.role.acts();
        view.controls.iter().filter(is).cloned().collect()
    };
    let (own, pages) = (of("Own "), of("Page "));
    assert_eq!((own.len(), pages.len()), (4, 8), "{:#?}", lines(&view));
    let ways: [fn(Control) -> Action; 2] = [Action::Press, Action::Unfold];
    // The row ends here if one of them opens: its list would be in the way of all the rest.
    for c in &own {
        for way in ways {
            stays_shut(browser, c, &act(mac, app, &view, way(c.clone())));
        }
    }
    // From here on each part is tried whatever became of those before it.
    let mut wrong = Vec::new();
    let mut part = |name: &str, tries: &dyn Fn()| {
        if catch_unwind(AssertUnwindSafe(tries)).is_err() {
            println!("       NOT RIGHT in {browser}: {name}");
            wrong.push(name.to_owned());
        }
    };
    // How many clicks the page has to have heard. Each press is one: two would shut again what it opened.
    let clicks = Cell::new(0);
    let one_each = |view: &View| {
        let (was, (on, now)) = (clicks.get(), last_click(view));
        clicks.set(now);
        assert_eq!(now, was, "{browser}: clicks heard, the last on {on}");
    };
    let pressed = |name: &str, way: fn(Control) -> Action| {
        let view = until(mac, app, name, |v| find(v, name).is_some());
        let c = find(&view, name).unwrap();
        let done = act(mac, app, &view, way(c.clone()));
        println!("       {}: {done:?}", c.line());
        assert!(done.is_ok(), "{browser}: {} is refused: {done:?}", c.line());
    };
    // Each opens as before, and what came up can be chosen from.
    for name in pages.iter().map(|c| c.label.as_str()).chain(["Maple"]) {
        part(name, &|| {
            for way in &ways[..if name == "Maple" { 1 } else { 2 }] {
                one_each(&until(mac, app, "the page", |_| true));
                pressed(name, *way);
                let next = clicks.get() + 1;
                until(mac, app, &format!("Heard {name} {next}"), |v| clicked(v, name) >= next);
                clicks.set(next);
            }
        });
    }
    // Whether a page hears a press on one to type in is the browser's to say.
    part("one click for each press", &|| one_each(&until(mac, app, "the page", |_| true)));
    part("Typed input", &|| {
        for way in ways {
            pressed("Typed input", way);
        }
    });
    // With the cursor on it a key opens the browser's own, and is for the page in a menu that the page draws. macOS says where
    // the cursor is once the browser is in front, and until then the hands refuse as if it were elsewhere.
    let press = |key: &str, on: &str, at: &str| {
        let last = RefCell::new(None);
        until(mac, app, &format!("{key} on {on}"), |v| {
            let (Some(on), Some(at)) = (find(v, on), find(v, at)) else { return false };
            if v.focus != Some(at.id) {
                act(mac, app, v, Action::Focus(on)).unwrap();
                if browser != "Safari" {
                    return false;
                }
            }
            let done = act(mac, app, v, Action::Keys(Chord::parse(key).unwrap(), Some(at.clone())));
            println!("       {key} on {}: {done:?}", at.line());
            let there = !matches!(done, Err(Trouble::Changed));
            *last.borrow_mut() = Some((at, done));
            there
        });
        last.take().unwrap()
    };
    for (on, at) in [("Page keys", "First"), ("Page bare", "Page bare"), ("Page around", "Page around")] {
        part(&format!("keys in {on}"), &|| {
            for key in ["down", "up"] {
                let (_, done) = press(key, on, at);
                assert!(matches!(done, Ok(Answer::Told)), "{browser}: {key} doesn't get to {on}: {done:?}");
                let heard = format!("Heard {key} in {on}");
                until(mac, app, &heard, |v| lines(v).iter().any(|l| l.contains(&heard)));
            }
        });
    }
    // One that opens nothing goes through.
    part("end on the browser's own", &|| {
        let (_, done) = press("end", "Own plain", "Own plain");
        assert!(matches!(done, Ok(Answer::Told)), "{browser}: end doesn't get to the list: {done:?}");
        until(mac, app, "Heard end in Own plain", |v| {
            lines(v).iter().any(|l| l.contains("Heard end in Own plain"))
        });
    });
    // The last that is judged, since a list that opened would be in the way. In Safari an agent isn't told
    // where the cursor is, and space goes nowhere then.
    part("keys on the browser's own", &|| {
        let keys = ["down", "up", "f4", "alt+down", "space"];
        for key in &keys[..if browser == "Safari" { 4 } else { 5 }] {
            for name in ["Own plain", "Own link"] {
                let (c, done) = press(key, name, name);
                stays_shut(browser, &c, &done);
            }
        }
    });
    for name in ["Pine", "Plum"] {
        if catch_unwind(AssertUnwindSafe(|| says_of_a_plain_one(browser, mac, app, name))).is_err() {
            println!("       PLAIN DIV in {browser}, {name}: it couldn't be tried");
        }
    }
    assert!(wrong.is_empty(), "{browser}: not right: {wrong:?}");
}
