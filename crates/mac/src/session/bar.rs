//! Which field of the browser's own has the cursor, such as the address bar: one that is in no page.

use engine::claims::{BAR, Own};
use engine::hands::{Kind, Moment};
use engine::view::Control;

use super::Session;
use super::ours::number;
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost};
use crate::kinds;

/// A field in a page can be this deep in it. Any deeper, and it isn't known whose it is.
const DEEPEST: usize = 200;

impl Session {
    /// The field of the browser's own that has the cursor while this window is in use, and which it is. Nothing if something else has it.
    pub(super) fn own_cursor(&mut self, window: u64, until: Moment) -> Result<Option<(Own, El)>, No> {
        if kinds::of(&self.key) != Kind::Browser {
            return Ok(None);
        }
        let el = match self.app.get("AXFocusedUIElement", until) {
            Err(Lost::Nothing) => return Ok(None),
            focus => focus?.element(),
        };
        let Some(el) = el else { return Ok(None) };
        if !FIELDS.contains(&el.get("AXRole", until)?.text().as_str()) {
            return Ok(None);
        }
        Ok(self.own(&el, window, until)?.map(|own| (own, el)))
    }

    /// The same for what a step uses, before it does.
    pub(crate) fn own_field(&mut self, c: &Control, window: u64, until: Moment) -> Option<Own> {
        let own = c.role.writes() && !c.place.is_page() && kinds::of(&self.key) == Kind::Browser;
        let el = self.kept.el(c.id).filter(|_| own)?;
        self.own(&el, window, until).ok()?
    }

    /// Nothing if it is in a page. In a page's question it is in that dialog, which has a number of its own.
    fn own(&mut self, field: &El, window: u64, until: Moment) -> Result<Option<Own>, No> {
        let mut at = field.clone();
        for _ in 0..DEEPEST {
            at = at.get("AXParent", until)?.element().ok_or(No::Cannot(BAR))?;
            match at.get("AXRole", until)?.text().as_str() {
                "AXWebArea" => return Ok(None),
                "AXSheet" | "AXWindow" => {
                    let within = at.window().and_then(|n| u64::try_from(n).ok());
                    let within = within.map_or_else(|| number(at.clone(), until), Ok)?;
                    let field = self.kept.id(field, false).0;
                    return Ok(Some(Own { window, within, field }));
                }
                _ => {}
            }
        }
        Err(No::Cannot(BAR))
    }
}
