//! Which field of the browser's own has the cursor, such as the address bar: one that is in no page. And Safari, where a field that is given
//! the cursor from behind takes the keyboard from the window that the person types in.

use engine::claims::{BAR, NOTHING_NAMED, Own};
use engine::hands::{Kind, Moment};
use engine::view::Control;

use super::ours::number;
use super::{SAFARI, Sends, Session};
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost};
use crate::{front, kinds};

/// A field in a page can be this deep in it. Any deeper, and it isn't known whose it is.
const DEEPEST: usize = 200;
const IN_SAFARI: &str = "another window of Safari is in use, and this field would take what is typed there. Buttons, boxes and links work now, and this works while Safari isn't in front";

impl Session {
    /// The field of the browser's own that has the cursor while this window is in use, and which it is. Nothing if something else has it.
    /// Refused if nothing is named, for whatever acts on the cursor.
    pub(super) fn own_cursor(
        &mut self,
        window: u64,
        sends: Sends,
        behind: bool,
        until: Moment,
    ) -> Result<Option<(Own, El)>, No> {
        if kinds::of(&self.key) != Kind::Browser {
            return Ok(None);
        }
        // From behind the agent's own cursor counts, which is brought there for the key.
        let el = match self.app.get("AXFocusedUIElement", until) {
            _ if behind && sends.acts && sends.first.is_some() => self.cursor_beside(true, until)?,
            _ if behind && sends.acts => self.agents_cursor(until)?,
            Err(Lost::Nothing) => None,
            focus => focus?.element(),
        };
        let Some(el) = el else {
            return if sends.acts { Err(No::Cannot(NOTHING_NAMED)) } else { Ok(None) };
        };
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

    /// Asked right before this is given the cursor. In Safari its window would have the keyboard from then on: 406 of the person's keys went
    /// into our field so (macOS 15, run 52267795740). Refused too if it can't be told which window they have.
    pub(crate) fn takes_no_keys(&self, c: &Control, until: Moment) -> Result<(), No> {
        if !c.role.writes() || self.key != SAFARI || !front::has(self.pid) {
            return Ok(());
        }
        let has = self.app.get("AXFocusedWindow", until).ok().and_then(|w| w.element());
        let has = has.and_then(|w| number(w, until).ok());
        let its = self.window_of(c, until).map(|(_, n)| n);
        if has.is_some() && has == its { Ok(()) } else { Err(No::Cannot(IN_SAFARI)) }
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
