//! The browser's own list isn't opened from behind, since it takes the person's keyboard. What a page makes itself still opens.

use std::cell::RefCell;

use hands::{Action, App, Control, Role, Trouble, View};
use mac_hands::Mac;

use super::{act, lines, until};

/// Pages give their lists other roles, and choices without words. In Safari each of them opens all the same.
pub(crate) const PAGE: &str = r#"<!doctype html><title>Lists</title><p id=heard>Heard nothing</p>
<select aria-label="Own plain"><option>Birch<option>Cedar</select>
<select aria-label="Own empty"><option value=""></option><option>Cedar</select>
<select aria-label="Own button" role=button aria-haspopup=menu><option>Birch<option>Cedar</select>
<select aria-label="Own link" role=link><option>Birch<option>Cedar</select>
<button aria-label="Page listbox" aria-haspopup=listbox aria-expanded=false>Birch</button>
<button aria-haspopup=menu>Page menu</button>
<button aria-haspopup=dialog>Page dialog</button>
<div role=button tabindex=0 aria-haspopup=true aria-expanded=false>Page div</div>
<div role=combobox tabindex=0 aria-label="Page combo" aria-haspopup=listbox aria-expanded=false>Birch</div>
<div id=more role=listbox aria-label=Trees hidden><div role=option>Maple</div></div>
<script>
let times = 0;
document.onclick = e => { more.hidden = false; heard.textContent = `Heard ${e.target.ariaLabel ?? e.target.textContent} ${++times}`; };
</script>"#;

pub(crate) fn tries(browser: &str, mac: &Mac, app: &App) {
    // WebKit makes some of a page's things anew just after it is loaded, so two reads have to agree.
    let last = RefCell::new(View::default());
    let calm = |v: &View| v.same(&last.replace(v.clone()));
    let mut view = until(mac, app, "the page of lists", |v| {
        calm(v) && !v.loading && v.controls.iter().any(|c| c.label == "Page combo")
    });
    let of = |whose: &str| -> Vec<Control> {
        let is = |c: &&Control| c.label.starts_with(whose) && matches!(c.role, Role::Popup | Role::Combo);
        view.controls.iter().filter(is).cloned().collect()
    };
    // Chrome tells the one with a link's role as a link, and it opens nothing there.
    let (own, pages) = (of("Own "), of("Page "));
    assert_eq!((own.len(), pages.len()), (if browser == "Safari" { 4 } else { 3 }, 5), "{:#?}", lines(&view));
    let ways: [fn(Control) -> Action; 2] = [Action::Press, Action::Unfold];
    for c in &own {
        for way in ways {
            let done = act(mac, app, &view, way(c.clone()));
            println!("       {}: {done:?}", c.line());
            assert!(
                matches!(done, Err(Trouble::Cannot(_))),
                "{browser}: {} may have opened: {done:?}",
                c.line()
            );
        }
    }
    // Each opens as before, and what came up can be chosen from.
    let mut steps: Vec<_> = pages.iter().flat_map(|c| ways.map(|way| (c.label.clone(), way))).collect();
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
}
