//! The browser's own list isn't opened from behind, since it takes the person's keyboard. What a page makes itself still opens.

use std::cell::RefCell;

use hands::{Action, Answer, App, Chord, Control, Role, Trouble, View};
use mac_hands::Mac;

use super::{act, lines, until};

/// Pages give their lists other roles, and choices without words. In Safari each of them opens all the same.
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
<div role=menu tabindex=0 aria-label="Page keys" aria-activedescendant=first><div role=menuitem id=first>First</div>
<div role=menuitem>Second</div></div>
<div role=menu tabindex=0 aria-label="Page bare"><div role=menuitem>Fourth</div></div>
<div role=group tabindex=0 aria-label="Page around"><div role=menu aria-label=Inner><div role=menuitem>Third</div></div></div>
<script>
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

pub(crate) fn tries(browser: &str, mac: &Mac, app: &App) {
    // WebKit makes some of a page's things anew just after it is loaded, so two reads have to agree.
    let last = RefCell::new(View::default());
    let calm = |v: &View| v.same(&last.replace(v.clone()));
    let mut view = until(mac, app, "the page of lists", |v| {
        calm(v) && !v.loading && v.controls.iter().any(|c| c.label == "Page combo")
    });
    let of = |whose: &str| -> Vec<Control> {
        let is = |c: &&Control| c.place.is_page() && c.label.starts_with(whose) && c.role.acts();
        view.controls.iter().filter(is).cloned().collect()
    };
    let (own, pages) = (of("Own "), of("Page "));
    assert_eq!((own.len(), pages.len()), (4, 8), "{:#?}", lines(&view));
    let ways: [fn(Control) -> Action; 2] = [Action::Press, Action::Unfold];
    for c in &own {
        for way in ways {
            stays_shut(browser, c, &act(mac, app, &view, way(c.clone())));
        }
    }
    // Each opens as before, and what came up can be chosen from. Safari's page hears nothing of a press on what it calls a
    // combobox while the cursor is elsewhere (macOS 26, run 52618655545), so there these only have to be let through.
    let (quiet, heard): (Vec<_>, Vec<_>) =
        pages.iter().partition(|c| browser == "Safari" && c.role == Role::Combo);
    let mut steps: Vec<_> = heard.iter().flat_map(|c| ways.map(|way| (c.label.clone(), way))).collect();
    steps.push(("Maple".into(), Action::Press));
    for (n, (name, way)) in steps.into_iter().enumerate() {
        let c = view
            .controls
            .iter()
            .find(|c| c.role.acts() && [c.label.as_str(), c.words()].contains(&name.as_str()));
        let c = c.unwrap_or_else(|| panic!("no {name}: {:#?}", lines(&view))).clone();
        println!("       {}: {:?}", c.line(), act(mac, app, &view, way(c.clone())));
        let heard = format!("Heard {name} {}", n + 1);
        view = until(mac, app, &heard, |v| lines(v).iter().any(|l| l.contains(&heard)));
    }
    // Last, since one that is heard after all would be counted above. Whether a page hears a press on one to type in is the
    // browser's to say.
    for name in quiet.iter().map(|c| c.label.as_str()).chain(["Typed input"]) {
        for way in ways {
            let c = view.controls.iter().find(|c| c.label == name).unwrap_or_else(|| panic!("no {name}"));
            let done = act(mac, app, &view, way(c.clone()));
            println!("       {}: {done:?}", c.line());
            assert!(done.is_ok(), "{browser}: {} is refused: {done:?}", c.line());
        }
    }
    // With the cursor on it a key opens the browser's own, and is for the page in a menu that the page draws. macOS says where
    // the cursor is once the browser is in front, and until then the hands refuse as if it were elsewhere.
    let press = |key: &str, on: &str, at: &str| {
        let find = |v: &View, name: &str| v.controls.iter().find(|c| c.label == name).cloned();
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
    let menus = [("Page keys", "First"), ("Page bare", "Page bare"), ("Page around", "Page around")];
    for (on, at) in menus {
        for key in ["down", "up"] {
            let (_, done) = press(key, on, at);
            assert!(matches!(done, Ok(Answer::Told)), "{browser}: {key} doesn't get to {on}: {done:?}");
            let heard = format!("Heard {key} in {on}");
            until(mac, app, &heard, |v| lines(v).iter().any(|l| l.contains(&heard)));
        }
    }
    // In Safari an agent isn't told where the cursor is, and space goes nowhere then.
    let keys = ["down", "up", "f4", "alt+down", "space"];
    for key in &keys[..if browser == "Safari" { 4 } else { 5 }] {
        for name in ["Own plain", "Own link"] {
            let (c, done) = press(key, name, name);
            stays_shut(browser, &c, &done);
        }
    }
    // One that opens nothing goes through.
    let (_, done) = press("end", "Own plain", "Own plain");
    assert!(matches!(done, Ok(Answer::Told)), "{browser}: end doesn't get to the list: {done:?}");
    until(mac, app, "Heard end in Own plain", |v| {
        lines(v).iter().any(|l| l.contains("Heard end in Own plain"))
    });
}
