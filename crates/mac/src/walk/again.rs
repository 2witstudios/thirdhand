//! One control looked at once more, just before it is used: is it still what was judged?

use engine::hands::Scope;
use engine::view::{Control, Role};
use std::collections::HashSet;

use super::{DEEPEST, Kept, Part, Spot, Tree, Walk, is_table};
use crate::ax::Lost;

/// What a read of the whole window would tell of this now. It asks only what this is in and what is in it, and in a table
/// all of its row: if that is another row by now, or says something else, this gets a new number ([`Kept::keep`]).
pub(crate) fn again<T: Tree>(tree: &T, kept: &mut Kept<T::El>, el: &T::El) -> Result<Control, Lost> {
    look(tree, kept, el).map(|(now, _)| now)
}

/// The same for something that is about to be used: it is gone if its window isn't one of the app's any more. An app can keep
/// a window that it has closed, and the button in there goes on answering as if nothing had happened.
pub(crate) fn there<T: Tree>(
    tree: &T,
    kept: &mut Kept<T::El>,
    el: &T::El,
    windows: impl FnOnce() -> Result<Vec<T::El>, Lost>,
) -> Result<Control, Lost> {
    let (now, outermost) = look(tree, kept, el)?;
    // Asked last, so that as little as can be lies between this and the use.
    if windows()?.contains(&outermost) { Ok(now) } else { Err(Lost::Gone) }
}

/// What it is now, and the outermost thing it is in.
fn look<T: Tree>(tree: &T, kept: &mut Kept<T::El>, el: &T::El) -> Result<(Control, T::El), Lost> {
    let id = kept.id(el, false);
    let mut around = Vec::new();
    let mut inner = el.clone();
    while around.len() < DEEPEST {
        // One that is held has lost its menu, and maybe with it what it is in.
        let list = kept.unfolded.filter(|_| kept.held.contains(&inner)).and_then(|id| kept.el(id));
        inner = match list.map_or_else(|| tree.parent(&inner), Ok) {
            Ok(outer) => outer,
            Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost),
            // Some say nothing of what they are in. On a page its place is then wrong, so it isn't used.
            Err(_) => break,
        };
        let facts = tree.facts(&inner)?;
        if facts.role == "AXApplication" {
            break;
        }
        around.push((inner.clone(), facts));
    }
    let outermost = around.last().map_or(el, |(el, _)| el).clone();
    let mut walk = Walk {
        tree,
        windows: &[],
        kept,
        scope: Scope::Visible,
        seen: 0,
        cut: false,
        loading: false,
        out: Vec::new(),
        rows: HashSet::new(),
        words: Vec::new(),
        silent: Vec::new(),
        named: false,
        pages: Vec::new(),
    };
    let mut at = Spot::default();
    if walk.kept.in_row(id) {
        // Tables inside a row are read with it.
        let table = around.iter().rposition(|(_, f)| is_table(f)).ok_or(Lost::Gone)?;
        let row = if table == 0 { el } else { &around[table - 1].0 };
        for (el, facts) in around[table..].iter().rev() {
            at = walk.enter(el, facts, &at)?.1;
        }
        tree.ahead(row, false);
        let held = walk.row(row, &at)?;
        let id = walk.kept.id(el, false);
        let now = held.into_iter().find(|c| c.id == id && c.role != Role::Text).ok_or(Lost::Gone)?;
        return Ok((now, outermost));
    }
    for (el, facts) in around.iter().rev() {
        at = walk.enter(el, facts, &at)?.1;
    }
    walk.go(el, &at)?;
    let first = walk.out.first().and_then(Part::told).cloned();
    let now = first.filter(|c| c.id == id && c.role != Role::Text).ok_or(Lost::Gone)?;
    Ok((now, outermost))
}

#[cfg(test)]
mod tests {
    use super::super::tests::Fake;
    use super::*;

    #[test]
    fn one_control_is_told_as_in_a_read_of_everything() {
        let mut w = Fake::default();
        w.has(0, "AXWindow", "Shop", "", &[1, 2, 3]);
        w.has(1, "AXButton", "Go", "", &[]);
        w.has(2, "AXWebArea", "", "", &[4]).address = "https://shop.example.com/".into();
        w.has(3, "AXPopUpButton", "Plan", "Free", &[5]);
        w.has(4, "AXWebArea", "", "", &[6]).address = "https://bank.example.com/".into();
        w.has(5, "AXMenu", "", "", &[7]);
        w.has(6, "AXButton", "", "", &[8, 9]);
        w.has(7, "AXMenuItem", "Team", "", &[]);
        w.has(8, "AXStaticText", "", "Pay", &[]);
        w.has(9, "AXStaticText", "", "now", &[]);
        let mut kept = Kept::new();
        kept.unfolded = Some(kept.id(&3, false));
        let all = w.read(&mut kept, Scope::Whole);
        let mut seen = 0;
        for el in [1, 3, 6, 7] {
            let id = kept.id(&el, false);
            let mut was = all.iter().find(|c| c.id == id).unwrap().clone();
            let now = again(&w, &mut kept, &el).unwrap();
            // How deep it stands is only for telling it.
            was.depth = now.depth;
            assert_eq!(now, was);
            seen += now.place.sites().len();
        }
        assert_eq!(seen, 2, "the button on the page in a page");
        w.all.get_mut(&4).unwrap().address = "https://other.example.com/".into();
        let id = kept.id(&6, false);
        assert_ne!(again(&w, &mut kept, &6).unwrap().place, all.iter().find(|c| c.id == id).unwrap().place);
        w.lost.insert(1, Lost::Gone);
        assert_eq!(again(&w, &mut kept, &1), Err(Lost::Gone));
    }
}
