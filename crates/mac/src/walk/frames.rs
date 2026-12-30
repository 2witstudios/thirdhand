//! Whose each part of a page is. A page can say that a frame in it is there for looks only, and then the browser leaves out that
//! another page begins there: its words and buttons stand among those of the page around it.

use std::rc::Rc;

use engine::place::{Place, Site};

use super::{Facts, Spot, Tree, Walk};
use crate::ax::Lost;

/// How often a page and a part of it are asked anew, if they don't fit. The page may have changed between two questions.
const TRIES: usize = 3;

/// A page, or a frame that nothing says is one.
pub(super) struct Page<E> {
    el: E,
    /// Where its text begins.
    begins: Vec<u8>,
    /// Where that of frames in it does.
    others: Vec<Vec<u8>>,
    webkit: bool,
}

/// Whose something is.
pub(super) struct Whose {
    pub(super) place: Place,
    /// The address of the page it is in.
    pub(super) page: Rc<str>,
    /// Which of the walk's pages that is.
    pub(super) within: Option<usize>,
    /// Whether it is a page itself.
    pub(super) begins: bool,
}

impl<T: Tree> Walk<'_, T> {
    pub(super) fn whose(&mut self, el: &T::El, f: &Facts<T::El>, at: &Spot) -> Result<Whose, Lost> {
        if f.role == "AXWebArea" {
            return self.begins(el, f, at, &f.address, true);
        }
        let inside =
            Whose { place: at.place.clone(), page: Rc::clone(&at.page), within: at.within, begins: false };
        let Some(n) = at.within else { return Ok(inside) };
        if self.pages[n].webkit {
            // What scrolls a frame has the frame's text already, and stands outside of its page.
            if f.role == "AXScrollArea" || self.is_in(n, el, f)? {
                return Ok(inside);
            }
            // Safari doesn't say whose it is.
            return self.begins(el, f, at, "", false);
        }
        if matches!(f.role.as_str(), "AXLink" | "AXImage") || f.address.is_empty() && !f.unread.address {
            return Ok(inside);
        }
        // A page that is written in could be called a field, and a picture with links in it is a group with an address the page chose.
        match self.tree.is_page(el)? {
            Some(false) => Ok(inside),
            Some(true) => self.begins(el, f, at, whole(&f.address), true),
            None => self.begins(el, f, at, "", false),
        }
    }

    /// Whether this is a part of that page. Every part of a page says where the page's text begins, and one of a frame where
    /// the frame's does.
    fn is_in(&mut self, page: usize, el: &T::El, f: &Facts<T::El>) -> Result<bool, Lost> {
        let of = &mut self.pages[page];
        if !f.begins.is_empty() {
            if f.begins == of.begins {
                return Ok(true);
            }
            if of.others.contains(&f.begins) {
                return Ok(false);
            }
        }
        for _ in 0..TRIES {
            let its = self.tree.begins(el)?;
            if its.is_empty() {
                return Ok(false);
            }
            let now = self.tree.begins(&of.el)?;
            if its == now {
                of.begins = now;
                return Ok(true);
            }
        }
        of.others.push(f.begins.clone());
        Ok(false)
    }

    fn begins(
        &mut self,
        el: &T::El,
        f: &Facts<T::El>,
        at: &Spot,
        address: &str,
        begins: bool,
    ) -> Result<Whose, Lost> {
        let webkit = match at.within {
            Some(n) => self.pages[n].webkit,
            None => self.tree.is_webkit(el)?,
        };
        self.pages.push(Page { el: el.clone(), begins: f.begins.clone(), others: Vec::new(), webkit });
        // Of what is in a page that can't be told nobody can say more. Each part as a page of its own would leave the ones around
        // it empty, and those aren't told.
        let same = !begins && address.is_empty() && at.place.sites().first() == Some(&&Site::Untold);
        let place = if same { at.place.clone() } else { Place::page(address, Some(&at.place)) };
        Ok(Whose { place, page: Rc::from(address), within: Some(self.pages.len() - 1), begins })
    }
}

/// Chrome cuts a very long address off. One without an end to its host doesn't say which that is.
fn whole(address: &str) -> &str {
    let cut = address.split_once("://").is_some_and(|(_, rest)| !rest.contains('/'));
    if cut { "" } else { address }
}

#[cfg(test)]
#[path = "../../tests/unit/frames.rs"]
mod tests;
