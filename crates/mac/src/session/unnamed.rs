//! What has the cursor in a browser that names nothing. From behind Safari names nothing for a field in a page, though the field itself says that it has it. Chrome
//! names nothing for a field of its own, and that one says that it hasn't. There only a text that the person left half typed tells (macOS 15, run 52300343394).

use engine::hands::{Kind, Moment};
use engine::view::{Control, Role};

use super::Session;
use super::ours::number;
use crate::ax::El;
use crate::kinds;
use crate::walk::Kept;

/// What the last read knew of that could tell it.
#[derive(Default)]
pub(crate) struct Writable {
    /// Whatever takes text, and whether it is in a page.
    fields: Vec<(El, bool)>,
    pages: Vec<El>,
}

impl Writable {
    pub(super) fn of(controls: &[Control], kept: &Kept<El>) -> Writable {
        let fields = controls.iter().filter(|c| c.role.writes());
        let pages = controls.iter().filter(|c| c.role == Role::Page);
        Writable {
            fields: fields.filter_map(|c| Some((kept.el(c.id)?, c.place.is_page()))).collect(),
            pages: pages.filter_map(|c| kept.el(c.id)).collect(),
        }
    }
}

pub(super) enum Unnamed {
    Had(El),
    /// More than one of the browser's own holds half a text.
    Untold,
    Nothing,
}

impl Session {
    pub(super) fn unnamed(&self, window: u64, until: Moment) -> Unnamed {
        if kinds::of(&self.key) != Kind::Browser {
            return Unnamed::Nothing;
        }
        let here = |el: &El| {
            let its = el.get("AXWindow", until).ok().and_then(|w| w.element());
            its.and_then(|w| number(w, until).ok()) == Some(window)
        };
        let says = |el: &El, name| el.get(name, until).map(|v| v.text()).ok();
        let page = self.writable.pages.iter().find(|p| here(p)).and_then(|p| says(p, "AXURL"));
        let mut half = Vec::new();
        for (el, in_page) in self.writable.fields.iter().filter(|(el, _)| here(el)) {
            if el.get("AXFocused", until).is_ok_and(|v| v.flag() == Some(true)) {
                return Unnamed::Had(el.clone());
            }
            let text = if *in_page { None } else { says(el, "AXValue") };
            half.extend(text.filter(|text| is_half(text, page.as_deref())).map(|_| el.clone()));
        }
        match &half[..] {
            [] => Unnamed::Nothing,
            [one] => Unnamed::Had(one.clone()),
            _ => Unnamed::Untold,
        }
    }
}

/// Whether it is known that the person typed this in a field of the browser's own. The address bar shows the page's address without its beginning, and letters of other
/// scripts as they are, so from the first of these on nothing is known.
fn is_half(text: &str, page: Option<&str>) -> bool {
    let plain = |s: &str| {
        let s = s.trim().to_lowercase();
        let s = s.split_once("://").map_or(&*s, |(_, rest)| rest);
        s.trim_start_matches("www.").trim_end_matches('/').to_owned()
    };
    let Some(page) = page.map(plain) else { return false };
    let text = plain(text);
    let known = page.find('%').into_iter().chain(page.find("xn--")).min();
    !text.is_empty() && known.map_or(text != page, |known| !text.starts_with(&page[..known]))
}

#[cfg(test)]
#[path = "../../tests/unit/unnamed.rs"]
mod tests;
